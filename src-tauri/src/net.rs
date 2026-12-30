//! Downloads that are either complete and verified or not there at all.

use futures_util::{stream, StreamExt, TryStreamExt};
use reqwest::Client;
use serde::de::DeserializeOwned;
use sha1::Sha1;
use sha2::digest::DynDigest;
use sha2::{Sha256, Sha512};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const ATTEMPTS: u32 = 3;

/// No limit for the whole download, only for a connection that does not start or stops moving.
pub fn client() -> Client {
    Client::builder()
        .user_agent(concat!("CalvosCraft-Launcher/", env!("CARGO_PKG_VERSION"), " (https://calvos.gg)"))
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .build()
        .expect("Error creando cliente HTTP")
}

#[derive(Debug, Clone)]
pub enum Hash {
    Sha1(String),
    Sha256(String),
    Sha512(String),
}

impl Hash {
    fn hasher(&self) -> Box<dyn DynDigest + Send> {
        match self {
            Hash::Sha1(_) => Box::new(Sha1::default()),
            Hash::Sha256(_) => Box::new(Sha256::default()),
            Hash::Sha512(_) => Box::new(Sha512::default()),
        }
    }

    fn accepts(&self, hasher: Box<dyn DynDigest + Send>) -> bool {
        let (Hash::Sha1(expected) | Hash::Sha256(expected) | Hash::Sha512(expected)) = self;
        hex::encode(hasher.finalize()).eq_ignore_ascii_case(expected)
    }

    pub fn matches(&self, bytes: &[u8]) -> bool {
        let mut hasher = self.hasher();
        hasher.update(bytes);
        self.accepts(hasher)
    }

    pub fn matches_file(&self, path: &Path) -> bool {
        let Ok(mut file) = File::open(path) else {
            return false;
        };
        let mut hasher = self.hasher();
        let mut buf = [0u8; 65536];
        loop {
            match file.read(&mut buf) {
                Ok(0) => return self.accepts(hasher),
                Ok(n) => hasher.update(&buf[..n]),
                Err(_) => return false,
            }
        }
    }
}

/// `mods/a.jar` + `part` = `mods/a.jar.part`
pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(suffix);
    PathBuf::from(name)
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().to_string()
}

/// Replaces the file in one step: a power cut leaves the old one or the new one, never half of it.
pub fn write_atomic(path: &Path, bytes: &[u8], private: bool) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let part = with_suffix(path, "part");
    let _ = fs::remove_file(&part); // `mode` below only applies to new files
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private; // The user's AppData folder is already closed to other users
    let mut file = options.open(&part)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&part, path)
}

async fn attempt(
    client: &Client,
    url: &str,
    part: &Path,
    hash: Option<&Hash>,
    on_progress: &(dyn Fn(f32) + Sync),
) -> Result<(), (String, bool)> {
    let resp = client
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| (e.to_string(), !e.status().is_some_and(|s| s.is_client_error())))?;
    let total = resp.content_length();
    let mut file = File::create(part).map_err(|e| (e.to_string(), false))?;
    let mut hasher = hash.map(Hash::hasher);
    let mut done = 0u64;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| (e.to_string(), true))?;
        file.write_all(&chunk).map_err(|e| (e.to_string(), false))?;
        if let Some(h) = hasher.as_mut() {
            h.update(&chunk);
        }
        done += chunk.len() as u64;
        if let Some(total) = total.filter(|t| *t > 0) {
            on_progress((done as f32 / total as f32).min(1.0));
        }
    }
    if total.is_some_and(|t| t != done) {
        return Err(("la descarga ha llegado incompleta".into(), true));
    }
    if let (Some(hash), Some(hasher)) = (hash, hasher) {
        if !hash.accepts(hasher) {
            return Err(("la huella del archivo no coincide".into(), true));
        }
    }
    file.sync_all().map_err(|e| (e.to_string(), false))
}

/// Downloads to `dest.part` and only gives it its name once it is complete and the hash matches.
pub async fn download(
    client: &Client,
    url: &str,
    dest: &Path,
    hash: Option<&Hash>,
    on_progress: &(dyn Fn(f32) + Sync),
) -> Result<(), String> {
    let fail = |detail: String| format!("No se ha podido descargar {}: {detail}", file_name(dest));
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| fail(e.to_string()))?;
    }
    let part = with_suffix(dest, "part");
    let mut tried = 0;
    loop {
        tried += 1;
        match attempt(client, url, &part, hash, on_progress).await {
            Ok(()) => return fs::rename(&part, dest).map_err(|e| fail(e.to_string())),
            Err((_, true)) if tried < ATTEMPTS => {
                tokio::time::sleep(Duration::from_secs(tried as u64 * 2)).await;
            }
            Err((detail, _)) => {
                let _ = fs::remove_file(&part);
                return Err(fail(detail));
            }
        }
    }
}

pub async fn download_if_needed(client: &Client, url: &str, dest: &Path, hash: &Hash) -> Result<(), String> {
    if hash.matches_file(dest) {
        return Ok(());
    }
    download(client, url, dest, Some(hash), &|_| {}).await
}

#[derive(Debug, Clone)]
pub struct Item {
    pub url: String,
    pub dest: PathBuf,
    pub hash: Hash,
}

/// Several at a time, skipping the ones that are already right. `on_done` receives how many are ready.
/// Two items must not share `dest`.
pub async fn download_all(
    client: &Client,
    items: Vec<Item>,
    at_once: usize,
    on_done: &(dyn Fn(usize) + Sync),
) -> Result<(), String> {
    let done = &AtomicUsize::new(0);
    stream::iter(items)
        .map(|item| async move {
            download_if_needed(client, &item.url, &item.dest, &item.hash).await?;
            on_done(done.fetch_add(1, Ordering::Relaxed) + 1);
            Ok(())
        })
        .buffer_unordered(at_once)
        .try_collect()
        .await
}

/// `what` completes «No se ha podido consultar…» for the player.
pub async fn get_json<T: DeserializeOwned>(client: &Client, url: &str, what: &str) -> Result<T, String> {
    let fail = |e: reqwest::Error| format!("No se ha podido consultar {what}: {e}");
    client
        .get(url)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(fail)?
        .json()
        .await
        .map_err(fail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Answers each connection with the next of `replies`, byte by byte, and hangs up.
    async fn server(replies: Vec<&'static str>) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/archivo.jar", listener.local_addr().unwrap());
        tokio::spawn(async move {
            for reply in replies {
                let (mut socket, _) = listener.accept().await.unwrap();
                let _ = socket.read(&mut [0u8; 4096]).await;
                let _ = socket.write_all(reply.as_bytes()).await;
            }
        });
        url
    }

    fn folder() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("calvoscraft-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    const GOOD: &str = "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nhola";
    const CUT: &str = "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nho";
    const MISSING: &str = "HTTP/1.1 404 Not Found\r\nContent-Length: 5\r\nConnection: close\r\n\r\nnada!";

    fn hash() -> Hash {
        Hash::Sha1("99800b85d3383e3a2fb45eb7d0066a4879a9dad0".into())
    }

    #[tokio::test]
    async fn a_cut_download_is_tried_again() {
        let dir = folder();
        let dest = dir.join("a.jar");
        let url = server(vec![CUT, GOOD]).await;
        download(&client(), &url, &dest, Some(&hash()), &|_| {}).await.unwrap();
        assert_eq!(fs::read(&dest).unwrap(), b"hola");
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    }

    #[tokio::test]
    async fn an_error_page_or_a_wrong_file_never_replaces_the_good_one() {
        let dir = folder();
        let dest = dir.join("a.jar");
        fs::write(&dest, "anterior").unwrap();
        let wrong = Hash::Sha1("00".repeat(20));
        for (replies, hash) in [(vec![MISSING], hash()), (vec![GOOD, GOOD, GOOD], wrong)] {
            let url = server(replies).await;
            let err = download(&client(), &url, &dest, Some(&hash), &|_| {}).await.unwrap_err();
            assert!(err.starts_with("No se ha podido descargar a.jar: "), "{err}");
            assert_eq!(fs::read(&dest).unwrap(), b"anterior");
            assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        }
    }

    #[test]
    fn write_atomic_replaces_and_protects() {
        let path = folder().join("sub/estado.json");
        for text in ["uno", "dos"] {
            write_atomic(&path, text.as_bytes(), true).unwrap();
            assert_eq!(fs::read_to_string(&path).unwrap(), text);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
    }
}
