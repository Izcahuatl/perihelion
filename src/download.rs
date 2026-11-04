use crate::events::DownloadEvent;
use crate::model::{ModelFile, ModelVariant};
use sha2::{Digest, Sha256};
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::sync::{Arc, mpsc::Sender};

type DownloadResult<T> = Result<T, Box<dyn std::error::Error>>;

pub fn verify_file(path: &Path, expected: &ModelFile) -> DownloadResult<()> {
    let mut file = std::fs::File::open(path)?;
    if file.metadata()?.len() != expected.size {
        return Err(format!(
            "{}: file size does not match the model manifest",
            expected.path
        )
        .into());
    }
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        let size = match file.read(&mut buffer) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if size == 0 {
            break;
        }
        digest.update(&buffer[..size]);
    }
    if format!("{:x}", digest.finalize()) != expected.sha256 {
        return Err(format!("{}: checksum mismatch. Use Verify / Repair.", expected.path).into());
    }
    Ok(())
}

pub fn verify_model(directory: &Path, variant: ModelVariant) -> DownloadResult<()> {
    for file in variant.files() {
        verify_file(&directory.join(file.path), file)?;
    }
    Ok(())
}

fn install_stream(
    reader: &mut impl Read,
    dest: &Path,
    expected: &ModelFile,
    tx: &Sender<DownloadEvent>,
) -> DownloadResult<()> {
    let temporary = dest.with_file_name(format!(
        "{}.part",
        dest.file_name()
            .ok_or("Invalid destination")?
            .to_string_lossy()
    ));
    let result = (|| -> DownloadResult<()> {
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut output = BufWriter::new(std::fs::File::create(&temporary)?);
        let mut buffer = vec![0; 262_144];
        let mut downloaded = 0u64;
        let mut digest = Sha256::new();
        let name: Arc<str> = Arc::from(expected.path);
        loop {
            let size = match reader.read(&mut buffer) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                result => result?,
            };
            if size == 0 {
                break;
            }
            downloaded += size as u64;
            if downloaded > expected.size {
                return Err("Response exceeds expected model file size".into());
            }
            digest.update(&buffer[..size]);
            output.write_all(&buffer[..size])?;
            let _ = tx.send(DownloadEvent::Progress {
                file: name.clone(),
                bytes: downloaded,
                total: expected.size,
            });
        }
        if downloaded != expected.size {
            return Err(format!(
                "Incomplete download: {downloaded} of {} bytes",
                expected.size
            )
            .into());
        }
        if format!("{:x}", digest.finalize()) != expected.sha256 {
            return Err("Downloaded file checksum mismatch".into());
        }
        output.flush()?;
        output.get_ref().sync_all()?;
        drop(output);
        std::fs::rename(&temporary, dest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

pub fn download_file_with_progress(
    url: &str,
    dest: &Path,
    expected: &ModelFile,
    tx: &Sender<DownloadEvent>,
) -> DownloadResult<()> {
    let mut response = minreq::get(url).with_timeout(3600).send_lazy()?;
    if response.status_code != 200 {
        return Err(format!("HTTP {}: {}", response.status_code, response.reason_phrase).into());
    }
    if let Some(length) = response.headers.get("content-length") {
        let length = length
            .parse::<u64>()
            .map_err(|_| "Invalid Content-Length")?;
        if length != expected.size {
            return Err("HTTP Content-Length does not match the model manifest".into());
        }
    }
    install_stream(&mut response, dest, expected, tx)
}

pub fn install_model(
    directory: &Path,
    variant: ModelVariant,
    tx: &Sender<DownloadEvent>,
) -> DownloadResult<()> {
    std::fs::create_dir_all(directory)?;
    for file in variant.files() {
        let dest = directory.join(file.path);
        let _ = tx.send(DownloadEvent::Checking(file.path.to_string()));
        if verify_file(&dest, file).is_ok() {
            let _ = tx.send(DownloadEvent::FileDone(file.path.to_string()));
            continue;
        }
        let url = variant.file_url(file);
        let mut last_error = None;
        for attempt in 0..3 {
            if attempt > 0 {
                let _ = tx.send(DownloadEvent::Checking(format!(
                    "Retry {attempt}/2: {}",
                    file.path
                )));
                std::thread::sleep(std::time::Duration::from_millis(500 * attempt));
            }
            match download_file_with_progress(&url, &dest, file, tx) {
                Ok(()) => {
                    last_error = None;
                    break;
                }
                Err(error) => last_error = Some(error),
            }
        }
        if let Some(error) = last_error {
            return Err(format!("{}: {error}", file.path).into());
        }
        let _ = tx.send(DownloadEvent::FileDone(file.path.to_string()));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
