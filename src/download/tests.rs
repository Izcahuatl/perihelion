use super::*;
use std::io::{Cursor, Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

const EXPECTED: ModelFile = ModelFile {
    path: "model.bin",
    size: 11,
    sha256: "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9",
};

struct TestDir(PathBuf);
impl TestDir {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target/download-tests")
            .join(format!(
                "{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn destination(&self) -> PathBuf {
        self.0.join("model.bin")
    }
}
impl Drop for TestDir {
    fn drop(&mut self) {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("target/download-tests")
            .canonicalize()
            .unwrap();
        let path = self.0.canonicalize().unwrap();
        assert!(path.starts_with(&root) && path != root);
        let _ = std::fs::remove_dir_all(path);
    }
}

#[test]
fn valid_download_is_verified_and_replaces_existing_destination() {
    let temp = TestDir::new();
    let dest = temp.destination();
    std::fs::write(&dest, b"old").unwrap();
    let (tx, _) = std::sync::mpsc::channel();
    let cancel = AtomicBool::new(false);
    install_stream(
        &mut Cursor::new(b"hello world"),
        &dest,
        &EXPECTED,
        ProgressContext::single(EXPECTED.size),
        &tx,
        &cancel,
        &|| {},
    )
    .unwrap();
    verify_file(&dest, &EXPECTED).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), b"hello world");
    assert!(!temp.0.join("model.bin.part").exists());
}

#[test]
fn truncated_and_same_size_corrupt_downloads_never_replace_existing_file() {
    for bytes in [
        b"hello".as_slice(),
        b"hello worle".as_slice(),
        b"hello world extra".as_slice(),
    ] {
        let temp = TestDir::new();
        let dest = temp.destination();
        std::fs::write(&dest, b"keep this").unwrap();
        let (tx, _) = std::sync::mpsc::channel();
        let cancel = AtomicBool::new(false);
        assert!(
            install_stream(
                &mut Cursor::new(bytes),
                &dest,
                &EXPECTED,
                ProgressContext::single(EXPECTED.size),
                &tx,
                &cancel,
                &|| {},
            )
            .is_err()
        );
        assert_eq!(std::fs::read(&dest).unwrap(), b"keep this");
        assert!(!temp.0.join("model.bin.part").exists());
    }
}

#[test]
fn midstream_read_error_is_not_treated_as_successful_eof() {
    struct Failing(bool);
    impl Read for Failing {
        fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            if self.0 {
                return Err(io::Error::new(
                    io::ErrorKind::ConnectionReset,
                    "interrupted transfer",
                ));
            }
            self.0 = true;
            bytes[..5].copy_from_slice(b"hello");
            Ok(5)
        }
    }
    let temp = TestDir::new();
    let (tx, _) = std::sync::mpsc::channel();
    let cancel = AtomicBool::new(false);
    let error = install_stream(
        &mut Failing(false),
        &temp.destination(),
        &EXPECTED,
        ProgressContext::single(EXPECTED.size),
        &tx,
        &cancel,
        &|| {},
    )
    .unwrap_err();
    assert!(error.to_string().contains("interrupted transfer"));
    assert!(!temp.destination().exists());
    assert!(!temp.0.join("model.bin.part").exists());
}

#[test]
fn cancelling_download_removes_part_file_and_returns_cancelled_error() {
    struct CancellingReader<'a> {
        sent: usize,
        cancel: &'a AtomicBool,
    }
    impl Read for CancellingReader<'_> {
        fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            if self.sent == 0 {
                self.sent = 5;
                bytes[..5].copy_from_slice(b"hello");
                self.cancel.store(true, Ordering::Relaxed);
                Ok(5)
            } else {
                Ok(0)
            }
        }
    }
    let temp = TestDir::new();
    let dest = temp.destination();
    let (tx, _) = std::sync::mpsc::channel();
    let cancel = AtomicBool::new(false);
    let mut reader = CancellingReader {
        sent: 0,
        cancel: &cancel,
    };
    let error = install_stream(
        &mut reader,
        &dest,
        &EXPECTED,
        ProgressContext::single(EXPECTED.size),
        &tx,
        &cancel,
        &|| {},
    )
    .unwrap_err();
    assert!(error.is::<DownloadCancelled>());
    assert!(!dest.exists());
    assert!(!temp.0.join("model.bin.part").exists());
}

#[test]
fn progress_updates_are_throttled_and_always_emit_final_byte_count() {
    struct ByteByByte(&'static [u8]);
    impl Read for ByteByByte {
        fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Ok(0);
            }
            bytes[0] = self.0[0];
            self.0 = &self.0[1..];
            Ok(1)
        }
    }
    let temp = TestDir::new();
    let (tx, rx) = std::sync::mpsc::channel();
    let cancel = AtomicBool::new(false);
    let wake_count = AtomicUsize::new(0);
    install_stream(
        &mut ByteByByte(b"hello world"),
        &temp.destination(),
        &EXPECTED,
        ProgressContext {
            file_index: 2,
            file_count: 6,
            completed_bytes: 100,
            overall_total: 200,
        },
        &tx,
        &cancel,
        &|| {
            wake_count.fetch_add(1, Ordering::Relaxed);
        },
    )
    .unwrap();
    drop(tx);
    let events = rx.into_iter().collect::<Vec<_>>();
    assert!(
        events.len() <= 2,
        "expected throttled updates, got {}",
        events.len()
    );
    assert_eq!(wake_count.load(Ordering::Relaxed), events.len());
    let Some(DownloadEvent::Progress {
        file_index,
        file_count,
        bytes,
        total,
        overall_bytes,
        overall_total,
        ..
    }) = events.last()
    else {
        panic!("expected final Progress event");
    };
    assert_eq!((*file_index, *file_count), (2, 6));
    assert_eq!((*bytes, *total), (11, 11));
    assert_eq!((*overall_bytes, *overall_total), (111, 200));
}

#[test]
fn request_timeout_scales_with_file_size() {
    assert_eq!(request_timeout_secs(12_000), MIN_REQUEST_TIMEOUT_SECS);
    assert!(request_timeout_secs(200_000_000) > MIN_REQUEST_TIMEOUT_SECS);
    assert_eq!(
        request_timeout_secs(2_000_000_000),
        MAX_REQUEST_TIMEOUT_SECS
    );
}

#[test]
fn existing_corruption_is_detected_by_size_and_digest() {
    let temp = TestDir::new();
    for bytes in [b"short".as_slice(), b"hello worle".as_slice()] {
        std::fs::write(temp.destination(), bytes).unwrap();
        assert!(verify_file(&temp.destination(), &EXPECTED).is_err());
    }
}

fn serve(response: &'static [u8]) -> (String, std::thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/model.bin", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        let mut request = [0; 2048];
        let _ = socket.read(&mut request);
        socket.write_all(response).unwrap();
    });
    (url, handle)
}

#[test]
fn missing_content_length_is_validated_using_manifest() {
    let (url, server) = serve(b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\nhello world");
    let temp = TestDir::new();
    let (tx, _) = std::sync::mpsc::channel();
    let cancel = AtomicBool::new(false);
    download_file_with_progress(
        &url,
        &temp.destination(),
        &EXPECTED,
        ProgressContext::single(EXPECTED.size),
        &tx,
        &cancel,
        &|| {},
    )
    .unwrap();
    server.join().unwrap();
    verify_file(&temp.destination(), &EXPECTED).unwrap();
}

#[test]
fn http_errors_wrong_lengths_and_interrupted_bodies_are_rejected() {
    let responses: &[&[u8]] = &[
        b"HTTP/1.1 404 Not Found\r\nContent-Length: 11\r\nConnection: close\r\n\r\nhello world",
        b"HTTP/1.1 200 OK\r\nContent-Length: 99\r\nConnection: close\r\n\r\nhello world",
        b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nConnection: close\r\n\r\nhello",
    ];
    for response in responses {
        let (url, server) = serve(response);
        let temp = TestDir::new();
        let (tx, _) = std::sync::mpsc::channel();
        let cancel = AtomicBool::new(false);
        assert!(
            download_file_with_progress(
                &url,
                &temp.destination(),
                &EXPECTED,
                ProgressContext::single(EXPECTED.size),
                &tx,
                &cancel,
                &|| {},
            )
            .is_err()
        );
        server.join().unwrap();
        assert!(!temp.destination().exists());
        assert!(!temp.0.join("model.bin.part").exists());
    }
}
