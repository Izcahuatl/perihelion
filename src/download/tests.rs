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
    install_stream(&mut Cursor::new(b"hello world"), &dest, &EXPECTED, &tx).unwrap();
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
        assert!(install_stream(&mut Cursor::new(bytes), &dest, &EXPECTED, &tx).is_err());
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
    let error =
        install_stream(&mut Failing(false), &temp.destination(), &EXPECTED, &tx).unwrap_err();
    assert!(error.to_string().contains("interrupted transfer"));
    assert!(!temp.destination().exists());
    assert!(!temp.0.join("model.bin.part").exists());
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
    download_file_with_progress(&url, &temp.destination(), &EXPECTED, &tx).unwrap();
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
        assert!(download_file_with_progress(&url, &temp.destination(), &EXPECTED, &tx).is_err());
        server.join().unwrap();
        assert!(!temp.destination().exists());
        assert!(!temp.0.join("model.bin.part").exists());
    }
}
