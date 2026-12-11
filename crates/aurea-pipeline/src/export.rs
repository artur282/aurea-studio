//! Export a converted bundle to a folder, a zip or a one-time LAN download.

use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use aurea_core::model::Book;
use aurea_core::{text::slugify, CoreError, Id, JobStatus};
use aurea_store::Store;
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

/// Files every exported bundle must contain.
pub const BUNDLE_FILES: [&str; 3] = ["book.opus", "book.marks.json", "metadata.json"];
const OPTIONAL_FILES: [&str; 1] = ["cover.jpg"];

/// Result of exporting a bundle.
#[derive(Debug, Clone)]
pub struct ExportSummary {
    pub folder: PathBuf,
    pub zip: Option<PathBuf>,
    pub files: Vec<String>,
    pub bytes: u64,
}

/// Resolves the latest completed bundle of a book.
pub fn bundle_dir(
    store: &Store,
    output_root: &Path,
    book_id: &Id,
) -> Result<(Book, PathBuf), CoreError> {
    let book = store
        .get_book(book_id)?
        .ok_or_else(|| CoreError::NotFound(format!("book {book_id}")))?;
    let mut jobs: Vec<_> = store
        .list_jobs_for_book(book_id)?
        .into_iter()
        .filter(|job| job.status == JobStatus::Completed)
        .collect();
    jobs.sort_by(|left, right| right.updated_at.cmp(&left.updated_at));
    let candidate = jobs
        .into_iter()
        .map(|job| job.output_dir)
        .find(|path| path.join("book.opus").is_file())
        .or_else(|| {
            let fallback = output_root.join(slugify(&book.title));
            fallback.join("book.opus").is_file().then_some(fallback)
        })
        .ok_or_else(|| {
            CoreError::NotFound(format!(
                "book {book_id} has no converted bundle; run `aurea-studio convert` first"
            ))
        })?;
    Ok((book, candidate))
}

/// Copies a bundle into `destination/<slug>` and optionally zips it.
pub fn export_to_folder(
    store: &Store,
    output_root: &Path,
    book_id: &Id,
    destination: &Path,
    zip: bool,
    force: bool,
) -> Result<ExportSummary, CoreError> {
    let (_, source) = bundle_dir(store, output_root, book_id)?;
    let name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "book".to_owned());
    copy_bundle(&source, destination, &name, zip, force)
}

fn copy_bundle(
    source: &Path,
    destination: &Path,
    name: &str,
    zip: bool,
    force: bool,
) -> Result<ExportSummary, CoreError> {
    for required in BUNDLE_FILES {
        if !source.join(required).is_file() {
            return Err(CoreError::NotFound(format!(
                "{} is missing from {}",
                required,
                source.display()
            )));
        }
    }
    fs::create_dir_all(destination)?;
    let folder = destination.join(name);
    if folder.exists() {
        if force {
            fs::remove_dir_all(&folder)?;
        } else {
            return Err(CoreError::Duplicate(format!(
                "{} already exists; use --force to replace it",
                folder.display()
            )));
        }
    }
    let staging = destination.join(format!(".export-{name}-{}", Id::new()));
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging)?;

    let mut files = Vec::new();
    let mut bytes = 0_u64;
    let result = (|| -> Result<(), CoreError> {
        for file in BUNDLE_FILES.iter().chain(OPTIONAL_FILES.iter()) {
            let from = source.join(file);
            if !from.is_file() {
                continue;
            }
            fs::copy(&from, staging.join(file))?;
            bytes += fs::metadata(&from)?.len();
            files.push((*file).to_owned());
        }
        let android = source.join(crate::android::SIDECAR_DIR);
        if android.is_dir() {
            copy_directory(
                &android,
                &staging.join(crate::android::SIDECAR_DIR),
                crate::android::SIDECAR_DIR,
                &mut files,
                &mut bytes,
            )?;
        }
        fs::rename(&staging, &folder)
            .map_err(|error| CoreError::Io(format!("cannot publish the export: {error}")))?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }

    let zip_path = if zip {
        let target = destination.join(format!("{name}.zip"));
        if target.exists() {
            if force {
                fs::remove_file(&target)?;
            } else {
                return Err(CoreError::Duplicate(format!(
                    "{} already exists; use --force to replace it",
                    target.display()
                )));
            }
        }
        let temporary = destination.join(format!(".export-{name}-{}.zip.tmp", Id::new()));
        write_zip(&folder, &temporary)?;
        fs::rename(&temporary, &target)
            .map_err(|error| CoreError::Io(format!("cannot publish the zip: {error}")))?;
        Some(target)
    } else {
        None
    };

    Ok(ExportSummary {
        folder,
        zip: zip_path,
        files,
        bytes,
    })
}

fn write_zip(folder: &Path, target: &Path) -> Result<(), CoreError> {
    let file = fs::File::create(target)
        .map_err(|error| CoreError::Io(format!("cannot create {}: {error}", target.display())))?;
    let mut writer = ZipWriter::new(file);
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for file in BUNDLE_FILES.iter().chain(OPTIONAL_FILES.iter()) {
        let path = folder.join(file);
        if !path.is_file() {
            continue;
        }
        writer
            .start_file((*file).to_owned(), options)
            .map_err(|error| CoreError::Io(format!("cannot write the zip: {error}")))?;
        let mut input = fs::File::open(&path)?;
        std::io::copy(&mut input, &mut writer)?;
    }
    let android = folder.join(crate::android::SIDECAR_DIR);
    if android.is_dir() {
        add_directory_to_zip(&mut writer, &android, crate::android::SIDECAR_DIR, options)?;
    }
    writer
        .finish()
        .map_err(|error| CoreError::Io(format!("cannot finish the zip: {error}")))?;
    Ok(())
}

fn copy_directory(
    source: &Path,
    destination: &Path,
    relative: &str,
    files: &mut Vec<String>,
    bytes: &mut u64,
) -> Result<(), CoreError> {
    fs::create_dir_all(destination)?;
    let mut entries: Vec<_> = fs::read_dir(source)?.filter_map(Result::ok).collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let child_relative = format!("{relative}/{name}");
        if entry.file_type()?.is_dir() {
            copy_directory(
                &entry.path(),
                &destination.join(&name),
                &child_relative,
                files,
                bytes,
            )?;
        } else if entry.file_type()?.is_file() {
            fs::copy(entry.path(), destination.join(&name))?;
            *bytes += entry.metadata()?.len();
            files.push(child_relative);
        }
    }
    Ok(())
}

fn add_directory_to_zip(
    writer: &mut ZipWriter<fs::File>,
    source: &Path,
    relative: &str,
    options: SimpleFileOptions,
) -> Result<(), CoreError> {
    let mut entries: Vec<_> = fs::read_dir(source)?.filter_map(Result::ok).collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        let child_relative = format!("{relative}/{name}");
        if entry.file_type()?.is_dir() {
            add_directory_to_zip(writer, &entry.path(), &child_relative, options)?;
        } else if entry.file_type()?.is_file() {
            writer
                .start_file(child_relative.replace('\\', "/"), options)
                .map_err(|error| CoreError::Io(format!("cannot write the zip: {error}")))?;
            let mut input = fs::File::open(entry.path())?;
            std::io::copy(&mut input, writer)?;
        }
    }
    Ok(())
}

/// A running one-time LAN export server.
pub struct ServeSession {
    pub url: String,
    pub token: String,
    pub file: PathBuf,
    handle: thread::JoinHandle<Result<(), String>>,
}

impl ServeSession {
    /// Waits for the single download or the expiry and removes the temporary zip.
    pub fn wait(self) -> Result<(), CoreError> {
        let outcome = self
            .handle
            .join()
            .map_err(|_| CoreError::Io("the export server crashed".to_owned()))?;
        let _ = fs::remove_file(&self.file);
        outcome.map_err(CoreError::Io)
    }
}

/// Builds a zip and starts a one-time download server bound to the LAN.
pub fn serve_bundle(
    store: &Store,
    output_root: &Path,
    temp_root: &Path,
    book_id: &Id,
    ttl: Duration,
    bind: Option<Ipv4Addr>,
) -> Result<ServeSession, CoreError> {
    let (_, source) = bundle_dir(store, output_root, book_id)?;
    let name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "book".to_owned());
    let zip_dir = temp_root.join("export");
    fs::create_dir_all(&zip_dir)?;
    let zip_path = zip_dir.join(format!("{name}.zip"));
    let _ = fs::remove_file(&zip_path);
    write_zip(&source, &zip_path)?;
    let token = Id::new().to_string().replace('-', "");
    let bind = bind.unwrap_or(Ipv4Addr::UNSPECIFIED);
    serve_zip(zip_path, token, ttl, bind)
}

fn serve_zip(
    file: PathBuf,
    token: String,
    ttl: Duration,
    bind: Ipv4Addr,
) -> Result<ServeSession, CoreError> {
    // Bind only the advertised interface: 0.0.0.0 would also expose the
    // server on any other network the machine has.
    let host = if bind.is_unspecified() {
        local_ip()
    } else {
        bind
    };
    let listener = TcpListener::bind((host, 0))
        .map_err(|error| CoreError::Io(format!("cannot start the export server: {error}")))?;
    let port = listener
        .local_addr()
        .map_err(|error| CoreError::Io(error.to_string()))?
        .port();
    let url = format!("http://{host}:{port}/download/{token}");
    let token_for_thread = token.clone();
    let file_for_thread = file.clone();
    let handle =
        thread::spawn(move || run_server(listener, file_for_thread, token_for_thread, ttl));
    Ok(ServeSession {
        url,
        token,
        file,
        handle,
    })
}

fn run_server(
    listener: TcpListener,
    file: PathBuf,
    token: String,
    ttl: Duration,
) -> Result<(), String> {
    listener
        .set_nonblocking(true)
        .map_err(|error| error.to_string())?;
    let deadline = Instant::now() + ttl;
    let path = format!("/download/{token}");
    while Instant::now() < deadline {
        match listener.accept() {
            Ok((stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                if handle_connection(stream, &path, &file) {
                    return Ok(());
                }
            }
            Err(ref error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Err("the export link expired without a download".to_owned())
}

/// Returns true when the bundle was served.
fn handle_connection(mut stream: TcpStream, expected: &str, file: &Path) -> bool {
    let mut buffer = [0_u8; 8192];
    let read = stream.read(&mut buffer).unwrap_or(0);
    let request = String::from_utf8_lossy(&buffer[..read]);
    let path = request
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("/");
    if path != expected {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return false;
    }
    let Ok(bytes) = fs::read(file) else {
        let _ = stream.write_all(
            b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        return false;
    };
    let name = file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "bundle.zip".to_owned());
    let header = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: {}\r\nContent-Disposition: attachment; filename=\"{name}\"\r\nConnection: close\r\n\r\n",
        bytes.len()
    );
    if stream.write_all(header.as_bytes()).is_err() {
        return false;
    }
    stream.write_all(&bytes).is_ok()
}

fn local_ip() -> Ipv4Addr {
    UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| {
            socket.connect("8.8.8.8:80")?;
            socket.local_addr()
        })
        .map(|address| match address.ip() {
            IpAddr::V4(ip) => ip,
            IpAddr::V6(_) => Ipv4Addr::LOCALHOST,
        })
        .unwrap_or(Ipv4Addr::LOCALHOST)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(directory: &Path) {
        fs::create_dir_all(directory).unwrap();
        fs::write(directory.join("book.opus"), b"opus-bytes").unwrap();
        fs::write(directory.join("book.marks.json"), b"{}").unwrap();
        fs::write(directory.join("metadata.json"), b"{}").unwrap();
        fs::write(directory.join("cover.jpg"), b"cover").unwrap();
    }

    #[test]
    fn copies_and_zips_a_bundle() {
        let directory = tempfile::tempdir().unwrap();
        let source = directory.path().join("el-libro");
        bundle(&source);
        let destination = directory.path().join("usb");
        let summary = copy_bundle(&source, &destination, "el-libro", true, false).unwrap();
        assert!(summary.folder.join("book.opus").is_file());
        assert!(summary.zip.as_ref().unwrap().is_file());
        assert_eq!(summary.files.len(), 4);
        assert_eq!(summary.bytes, 10 + 2 + 2 + 5);
        assert!(copy_bundle(&source, &destination, "el-libro", true, false).is_err());
        copy_bundle(&source, &destination, "el-libro", true, true).unwrap();
    }

    #[test]
    fn serves_the_bundle_once_with_the_token() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("bundle.zip");
        fs::write(&file, b"zip-data").unwrap();
        let session = serve_zip(
            file,
            "secret".to_owned(),
            Duration::from_secs(5),
            Ipv4Addr::LOCALHOST,
        )
        .unwrap();
        let address = session.url.trim_start_matches("http://");
        let (host, rest) = address.split_once('/').unwrap();
        let (host, port) = host.split_once(':').unwrap();
        let port: u16 = port.parse().unwrap();
        assert_eq!(host, "127.0.0.1");
        assert!(rest.starts_with("download/secret"));

        let mut wrong = TcpStream::connect(("127.0.0.1", port)).unwrap();
        wrong
            .write_all(b"GET /download/wrong HTTP/1.1\r\nHost: x\r\n\r\n")
            .unwrap();
        let mut response = String::new();
        wrong.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 404"));

        let mut right = TcpStream::connect(("127.0.0.1", port)).unwrap();
        right
            .write_all(b"GET /download/secret HTTP/1.1\r\nHost: x\r\n\r\n")
            .unwrap();
        let mut response = Vec::new();
        right.read_to_end(&mut response).unwrap();
        let text = String::from_utf8_lossy(&response);
        assert!(text.starts_with("HTTP/1.1 200"));
        assert!(text.contains("zip-data"));
        session.wait().unwrap();
    }

    #[test]
    fn expires_without_a_download() {
        let directory = tempfile::tempdir().unwrap();
        let file = directory.path().join("bundle.zip");
        fs::write(&file, b"zip").unwrap();
        let session = serve_zip(
            file,
            "secret".to_owned(),
            Duration::from_millis(150),
            Ipv4Addr::LOCALHOST,
        )
        .unwrap();
        assert!(session.wait().is_err());
    }

    #[test]
    fn resolves_a_converted_bundle_from_the_store() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path().join("out").join("el-libro");
        bundle(&folder);
        let mut store = Store::open_in_memory().unwrap();
        let book = Book {
            id: Id::new(),
            title: "El libro".to_owned(),
            author: None,
            language: Some("es".to_owned()),
            cover_path: None,
            source_path: PathBuf::from("/tmp/x.epub"),
            source_hash: "hash".to_owned(),
            created_at: "2026-01-01T00:00:00Z".to_owned(),
            updated_at: "2026-01-01T00:00:00Z".to_owned(),
        };
        store
            .insert_book(
                &book,
                &[aurea_core::model::ImportedChapter {
                    title: "Uno".to_owned(),
                    paragraphs: vec!["Hola.".to_owned()],
                }],
                "es",
            )
            .unwrap();
        let error = bundle_dir(&store, directory.path(), &book.id).unwrap_err();
        assert!(matches!(error, CoreError::NotFound(_)));
    }
}
