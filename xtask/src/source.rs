//! Where the official files come from: the network, or a folder they were downloaded to.

use crate::Result;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

const ATTEMPTS: u64 = 3;

/// What a portal needs in a request.
#[derive(Default)]
pub struct Portal {
    pub cookie: &'static str,
    /// A PEM certificate to trust besides the ones of the system.
    pub root: Option<&'static [u8]>,
}

pub enum Source {
    Official,
    Folder(PathBuf),
}

impl Source {
    /// Reads `url`, or `file` when the source is a folder.
    pub fn read(&self, file: &str, url: &str) -> Result<Vec<u8>> {
        self.read_from(file, url, &Portal::default())
    }

    /// The same as `read`, for a portal that needs more than a plain request.
    pub fn read_from(&self, file: &str, url: &str, portal: &Portal) -> Result<Vec<u8>> {
        match self {
            Source::Folder(folder) => {
                let path = folder.join(file);
                std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()).into())
            }
            Source::Official => download(url, portal),
        }
    }
}

/// Downloads `url`, retrying the failures the government portals have while they are busy.
fn download(url: &str, portal: &Portal) -> Result<Vec<u8>> {
    let mut client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(60));

    if let Some(root) = portal.root {
        client = client.add_root_certificate(reqwest::Certificate::from_pem(root)?);
    }

    let client = client.build()?;
    let mut attempt = 1;

    loop {
        let mut request = client.get(url);

        if !portal.cookie.is_empty() {
            request = request.header("Cookie", portal.cookie);
        }

        let error = match request.send() {
            Ok(response) if response.status().is_success() => match response.bytes() {
                Ok(bytes) => return Ok(bytes.to_vec()),
                Err(error) => error.to_string(),
            },
            Ok(response) => {
                let status = response.status();

                if !status.is_server_error() && status.as_u16() != 429 {
                    return Err(format!("{url} answered {status}").into());
                }

                format!("{url} answered {status}")
            }
            Err(error) => format!("{error:?}"),
        };

        if attempt == ATTEMPTS {
            return Err(error.into());
        }

        sleep(Duration::from_secs(attempt));
        attempt += 1;
    }
}

/// Reads one file of a zip archive.
pub fn read_zip_file(archive: &[u8], name: &str) -> Result<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(archive))?;
    let mut file = archive
        .by_name(name)
        .map_err(|error| format!("{name}: {error}"))?;
    let mut content = Vec::new();

    file.read_to_end(&mut content)?;

    Ok(content)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;

    /// Builds a zip archive, the way a source publishes one.
    pub fn zip_files(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));

        for (name, content) in files {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(content).unwrap();
        }

        writer.finish().unwrap().into_inner()
    }

    #[test]
    fn test_read_zip_file() {
        let archive = zip_files(&[("a.csv", b"a"), ("b.csv", b"b")]);

        assert_eq!(read_zip_file(&archive, "b.csv").unwrap(), b"b");
        assert!(read_zip_file(&archive, "c.csv").is_err());
        assert!(read_zip_file(b"<html>", "a.csv").is_err());
    }

    /// Answers one request with each of `responses` and gives the address to request.
    fn serve(responses: &'static [&'static str]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/a.csv", listener.local_addr().unwrap());

        std::thread::spawn(move || {
            for response in responses {
                let (mut stream, _) = listener.accept().unwrap();
                let _ = stream.read(&mut [0; 4096]).unwrap();
                stream.write_all(response.as_bytes()).unwrap();
            }
        });

        url
    }

    #[test]
    fn test_download_retries_a_busy_server() {
        let url = serve(&[
            "HTTP/1.1 503 Service Unavailable\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
        ]);

        assert_eq!(Source::Official.read("a.csv", &url).unwrap(), b"ok");
    }

    #[test]
    fn test_download_rejects_an_error_page() {
        let url =
            serve(&["HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\nConnection: close\r\n\r\nno"]);

        assert!(Source::Official.read("a.csv", &url).is_err());
    }

    #[test]
    fn test_read_folder_without_the_file() {
        let source = Source::Folder(PathBuf::from("does-not-exist"));

        assert!(source.read("a.csv", "https://example.com/a.csv").is_err());
    }
}
