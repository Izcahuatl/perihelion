use crate::events::DownloadEvent;
use crate::model::{ModelFile, ModelVariant};
use sha2::{Digest, Sha256};
use std::fmt;
use std::io::{self, BufWriter, Read, Write};
use std::path::Path;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::Sender,
};
use std::time::{Duration, Instant};

type DownloadResult<T> = Result<T, Box<dyn std::error::Error>>;

pub(crate) const PROGRESS_THROTTLE: Duration = Duration::from_millis(80);
const MIN_REQUEST_TIMEOUT_SECS: u64 = 60;
const MAX_REQUEST_TIMEOUT_SECS: u64 = 1800;

#[derive(Debug, Clone, Copy)]
pub struct DownloadCancelled;

impl fmt::Display for DownloadCancelled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Download cancelled")
    }
}

impl std::error::Error for DownloadCancelled {}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ProgressContext {
    pub file_index: usize,
    pub file_count: usize,
    pub completed_bytes: u64,
    pub overall_total: u64,
}

impl ProgressContext {
    #[cfg(test)]
    pub fn single(total: u64) -> Self {
        Self {
            file_index: 1,
            file_count: 1,
            completed_bytes: 0,
            overall_total: total,
        }
    }
}

fn request_timeout_secs(file_size: u64) -> u64 {
    // minreq's with_timeout is a total request deadline, so scale by file size:
    // fail fast for small files (~60s) without aborting large 2GB downloads.
    (MIN_REQUEST_TIMEOUT_SECS + file_size / 250_000)
        .clamp(MIN_REQUEST_TIMEOUT_SECS, MAX_REQUEST_TIMEOUT_SECS)
}

fn is_cancelled(cancel: &AtomicBool) -> bool {
    cancel.load(Ordering::Relaxed)
}

fn sleep_cancellable(duration: Duration, cancel: &AtomicBool) -> bool {
    let mut remaining = duration;
    let slice = Duration::from_millis(50);
    while !remaining.is_zero() {
        if is_cancelled(cancel) {
            return true;
        }
        let step = remaining.min(slice);
        std::thread::sleep(step);
        remaining = remaining.saturating_sub(step);
    }
    is_cancelled(cancel)
}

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
    progress: ProgressContext,
    tx: &Sender<DownloadEvent>,
    cancel: &AtomicBool,
    on_update: &dyn Fn(),
) -> DownloadResult<()> {
    let temporary = dest.with_file_name(format!(
        "{}.part",
        dest.file_name()
            .ok_or("Invalid destination")?
            .to_string_lossy()
    ));
    let result = (|| -> DownloadResult<()> {
        if is_cancelled(cancel) {
            return Err(Box::new(DownloadCancelled));
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut output = BufWriter::new(std::fs::File::create(&temporary)?);
        let mut buffer = vec![0; 262_144];
        let mut downloaded = 0u64;
        let mut digest = Sha256::new();
        let name: Arc<str> = Arc::from(expected.path);
        let started_at = Instant::now();
        let mut last_emit: Option<Instant> = None;
        loop {
            if is_cancelled(cancel) {
                return Err(Box::new(DownloadCancelled));
            }
            let size = match reader.read(&mut buffer) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                result => result?,
            };
            if size == 0 {
                break;
            }
            if is_cancelled(cancel) {
                return Err(Box::new(DownloadCancelled));
            }
            downloaded += size as u64;
            if downloaded > expected.size {
                return Err("Response exceeds expected model file size".into());
            }
            digest.update(&buffer[..size]);
            output.write_all(&buffer[..size])?;

            let now = Instant::now();
            let should_emit = downloaded == expected.size
                || last_emit.is_none_or(|prev| now.duration_since(prev) >= PROGRESS_THROTTLE);
            if should_emit {
                let elapsed = now.duration_since(started_at).as_secs_f64().max(0.001);
                let bytes_per_sec = downloaded as f64 / elapsed;
                let _ = tx.send(DownloadEvent::Progress {
                    file: name.clone(),
                    file_index: progress.file_index,
                    file_count: progress.file_count,
                    bytes: downloaded,
                    total: expected.size,
                    overall_bytes: progress.completed_bytes.saturating_add(downloaded),
                    overall_total: progress.overall_total,
                    bytes_per_sec,
                });
                on_update();
                last_emit = Some(now);
            }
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
        if is_cancelled(cancel) {
            return Err(Box::new(DownloadCancelled));
        }
        std::fs::rename(&temporary, dest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

pub(crate) fn download_file_with_progress(
    url: &str,
    dest: &Path,
    expected: &ModelFile,
    progress: ProgressContext,
    tx: &Sender<DownloadEvent>,
    cancel: &AtomicBool,
    on_update: &dyn Fn(),
) -> DownloadResult<()> {
    if is_cancelled(cancel) {
        return Err(Box::new(DownloadCancelled));
    }
    let timeout = request_timeout_secs(expected.size);
    let mut response = minreq::get(url).with_timeout(timeout).send_lazy()?;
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
    install_stream(
        &mut response,
        dest,
        expected,
        progress,
        tx,
        cancel,
        on_update,
    )
}

pub fn install_model(
    directory: &Path,
    variant: ModelVariant,
    tx: &Sender<DownloadEvent>,
    cancel: &AtomicBool,
    on_update: impl Fn(),
) -> DownloadResult<()> {
    std::fs::create_dir_all(directory)?;
    let files = variant.files();
    let file_count = files.len();
    let overall_total: u64 = files.iter().map(|f| f.size).sum();
    let mut completed_bytes = 0u64;

    for (idx, file) in files.iter().enumerate() {
        if is_cancelled(cancel) {
            return Err(Box::new(DownloadCancelled));
        }
        let file_index = idx + 1;
        let dest = directory.join(file.path);
        let _ = tx.send(DownloadEvent::Checking {
            label: format!("Checking: {}", file.path),
            file_index,
            file_count,
            overall_bytes: completed_bytes,
            overall_total,
        });
        on_update();
        if verify_file(&dest, file).is_ok() {
            completed_bytes = completed_bytes.saturating_add(file.size);
            let _ = tx.send(DownloadEvent::FileDone(file.path.to_string()));
            on_update();
            continue;
        }
        let url = variant.file_url(file);
        let progress = ProgressContext {
            file_index,
            file_count,
            completed_bytes,
            overall_total,
        };
        let mut last_error = None;
        for attempt in 0..3 {
            if is_cancelled(cancel) {
                return Err(Box::new(DownloadCancelled));
            }
            if attempt > 0 {
                let _ = tx.send(DownloadEvent::Checking {
                    label: format!("Retry {attempt}/2: {}", file.path),
                    file_index,
                    file_count,
                    overall_bytes: completed_bytes,
                    overall_total,
                });
                on_update();
                if sleep_cancellable(Duration::from_millis(500 * attempt), cancel) {
                    return Err(Box::new(DownloadCancelled));
                }
            }
            match download_file_with_progress(&url, &dest, file, progress, tx, cancel, &on_update) {
                Ok(()) => {
                    last_error = None;
                    break;
                }
                Err(error) => {
                    if error.is::<DownloadCancelled>() {
                        return Err(error);
                    }
                    last_error = Some(error);
                }
            }
        }
        if let Some(error) = last_error {
            return Err(format!("{}: {error}", file.path).into());
        }
        completed_bytes = completed_bytes.saturating_add(file.size);
        let _ = tx.send(DownloadEvent::FileDone(file.path.to_string()));
        on_update();
    }
    Ok(())
}

#[cfg(test)]
mod tests;
