use crate::interface;
use crate::net::{download, with_suffix, write_atomic, Hash};
use reqwest::Client;
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

pub const REPO: &str = "NkrowOne/CalvosCraft-Launcher";
/// Another one only when compiling, for the tests with a false GitHub.
const API: &str = match option_env!("CALVOSCRAFT_API") {
    Some(api) => api,
    None => "https://api.github.com",
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    /// Only the page changes: the program does not have to be opened again
    pub inside: bool,
    pub release_notes: String,
    pub html_url: String,
}

/// A version found in GitHub, with the file for this computer.
#[derive(Debug, Clone)]
pub struct Update {
    pub version: String,
    name: String,
    url: String,
    hash: Hash,
    pub inside: bool,
    found: Instant,
}

impl Update {
    fn staged(&self) -> PathBuf {
        if self.inside {
            return interface::file(&self.version);
        }
        crate::config::data_dir().join("updates").join(format!("{}-{}", self.version, self.name))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdaterProgress {
    pub status: String, // "downloading" | "ready"
    pub version: String,
    pub percent: f32,
}

#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    body: Option<String>,
    html_url: String,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhRef {
    #[serde(rename = "ref")]
    name: String,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    /// "sha256:…", calculated by GitHub
    digest: Option<String>,
}

fn is_newer(latest: &str, current: &str) -> bool {
    match (Version::parse(latest), Version::parse(current)) {
        (Ok(latest), Ok(current)) => latest > current,
        _ => false,
    }
}

/// Only one way of updating in each system. The Windows installer would leave a second copy in another folder.
fn asset_suffix() -> &'static str {
    if cfg!(target_os = "windows") {
        "Windows-Portable.zip"
    } else if cfg!(target_os = "macos") {
        ".dmg"
    } else if std::env::var_os("APPIMAGE").is_some() {
        ".AppImage"
    } else {
        ".deb"
    }
}

fn pick_update(rel: &GhRelease, suffix: &str) -> Option<Update> {
    let asset = rel.assets.iter().find(|a| a.name.ends_with(suffix))?;
    let sha256 = asset.digest.as_deref()?.strip_prefix("sha256:")?;
    Some(Update {
        version: rel.tag_name.trim_start_matches('v').to_string(),
        name: Path::new(&asset.name).file_name()?.to_str()?.to_string(),
        url: asset.browser_download_url.clone(),
        hash: Hash::Sha256(sha256.to_string()),
        inside: false,
        found: Instant::now(),
    })
}

fn failed(e: impl std::fmt::Display) -> String {
    format!("No se han podido comprobar las actualizaciones: {e}")
}

/// Nothing if GitHub does not have it.
async fn ask<T: serde::de::DeserializeOwned>(client: &Client, path: &str) -> Result<Option<T>, String> {
    let resp = client
        .get(format!("{API}/repos/{REPO}/{path}"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(failed)?;
    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(failed(resp.status()));
    }
    resp.json().await.map(Some).map_err(failed)
}

/// `interfaz-1.4.0-1.4.2`: the page 1.4.2, for the program 1.4.0.
fn newest_page(refs: &[GhRef], program: &str) -> Option<(Version, String)> {
    let prefix = format!("interfaz-{program}-");
    refs.iter()
        .filter_map(|r| {
            let tag = r.name.strip_prefix("refs/tags/")?;
            let version = Version::parse(tag.strip_prefix(&prefix)?).ok()?;
            (version.pre.is_empty() && version.build.is_empty()).then(|| (version, tag.to_string()))
        })
        .max()
}

/// The last page for that program, if it is `wanted`.
async fn find_page(
    client: &Client,
    program: &str,
    wanted: impl Fn(&str) -> bool,
) -> Result<Option<(GhRelease, Update)>, String> {
    let path = format!("git/matching-refs/tags/interfaz-{program}-");
    let refs: Vec<GhRef> = ask(client, &path).await?.unwrap_or_default();
    let Some((version, tag)) = newest_page(&refs, program).filter(|(v, _)| wanted(&v.to_string())) else {
        return Ok(None);
    };
    let Some(rel) = ask::<GhRelease>(client, &format!("releases/tags/{tag}")).await? else {
        return Ok(None);
    };
    let update = pick_update(&rel, "interfaz.zip").map(|u| Update { version: version.to_string(), inside: true, ..u });
    Ok(update.map(|u| (rel, u)))
}

/// A new program or, if there is none, a new page for this one.
pub async fn check_for_update(client: &Client) -> Result<(LauncherUpdateInfo, Option<Update>), String> {
    // GitHub never gives a prerelease as the latest: the modpack and the pages are published as such
    let program = ask::<GhRelease>(client, "releases/latest").await?.and_then(|rel| {
        let update = pick_update(&rel, asset_suffix()).filter(|u| is_newer(&u.version, interface::PROGRAM))?;
        Some((rel, update))
    });
    let found = match program {
        Some(found) => Some(found),
        None => find_page(client, interface::PROGRAM, interface::wants).await?,
    };
    let current = interface::version();
    let (rel, update) = found.unzip();
    let info = LauncherUpdateInfo {
        latest_version: update.as_ref().map_or_else(|| current.clone(), |u| u.version.clone()),
        current_version: current,
        update_available: update.is_some(),
        inside: update.as_ref().is_some_and(|u| u.inside),
        html_url: rel.as_ref().map_or_else(|| format!("https://github.com/{REPO}/releases"), |r| r.html_url.clone()),
        release_notes: rel.and_then(|r| r.body).unwrap_or_default(),
    };
    Ok((info, update))
}

/// How long an answer from GitHub is good enough to install without asking again.
const FRESH: Duration = Duration::from_secs(5 * 60);

/// The offer may have been on screen for hours: if there is something newer by now, that is what is installed.
pub async fn latest(app: &AppHandle, client: &Client, offered: Update) -> Update {
    if offered.found.elapsed() < FRESH {
        return offered;
    }
    let newer = async {
        let (_, found) = check_for_update(client).await.ok()?;
        let found = found.filter(|u| is_newer(&u.version, &offered.version))?;
        download_update(app, client, &found).await.ok()?;
        Some(found)
    };
    // With a bad connection, the one that is already here
    tokio::time::timeout(Duration::from_secs(60), newer).await.ok().flatten().unwrap_or(offered)
}

/// The new program opens with its last page, instead of asking for it as another update.
async fn download_page_ahead(client: &Client, program: &str) -> Option<()> {
    let (_, page) = find_page(client, program, |v| is_newer(v, program)).await.ok()??;
    download(client, &page.url, &page.staged(), Some(&page.hash), &|_| {}).await.ok()?;
    let Hash::Sha256(sha256) = &page.hash else {
        return None;
    };
    interface::stage_ahead(program, &page.version, sha256).ok()
}

/// Downloads the update, checks it against the hash given by GitHub and emits the progress.
pub async fn download_update(app: &AppHandle, client: &Client, update: &Update) -> Result<(), String> {
    let emit = |status: &str, percent: f32| {
        let _ = app.emit(
            "launcher-update-progress",
            UpdaterProgress { status: status.to_string(), version: update.version.clone(), percent },
        );
    };
    let dest = update.staged();
    if !update.hash.matches_file(&dest) {
        emit("downloading", 0.0);
        let shown = AtomicU32::new(0);
        download(client, &update.url, &dest, Some(&update.hash), &|done| {
            // The page only needs to know when it moves
            let percent = (done * 100.0) as u32;
            if shown.swap(percent, Ordering::Relaxed) != percent {
                emit("downloading", done);
            }
        })
        .await?;
    }
    if update.inside {
        if let Hash::Sha256(sha256) = &update.hash {
            interface::stage(&update.version, sha256)?;
        }
        emit("ready", 1.0);
        return Ok(());
    }
    // If it does not arrive, the new program will look for it
    let _ = tokio::time::timeout(Duration::from_secs(20), download_page_ahead(client, &update.version)).await;
    // Now, so that installing it is only a change of names. If it fails, it is tried again on installing
    let ready = update.clone();
    let _ = tauri::async_runtime::spawn_blocking(move || own_program().map(|p| prepare_program(&ready, &p))).await;
    emit("ready", 1.0);
    Ok(())
}

/// Puts the new program in the place of the one that is running, which stays beside it as `.old`.
/// Windows does not allow a running program to be deleted, but it does allow it to be renamed.
fn replace_program(new: &Path, target: &Path) -> io::Result<()> {
    let old = with_suffix(target, "old");
    let _ = fs::remove_file(&old);
    rename(target, &old)?;
    rename(new, target).inspect_err(|_| {
        let _ = rename(&old, target);
    })
}

/// With several chances: the antivirus holds a new program for a moment while it looks at it.
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    for _ in 0..8 {
        match fs::rename(from, to) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(250)),
            done => return done,
        }
    }
    fs::rename(from, to)
}

fn restore_program(target: &Path) {
    let _ = fs::remove_file(target);
    let _ = rename(&with_suffix(target, "old"), target);
}

/// The program that has to be replaced, if this copy of the launcher can do it.
fn own_program() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        std::env::current_exe().ok()
    } else {
        std::env::var_os("APPIMAGE").map(PathBuf::from)
    }
}

/// The previous version is still closing when the new one starts, so it has several chances.
pub fn remove_leftovers() {
    let Some(program) = own_program() else {
        return;
    };
    let old = with_suffix(&program, "old");
    for _ in 0..40 {
        if !old.exists() || fs::remove_file(&old).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// The program that comes in the update: inside a ZIP in Windows, as it is in Linux.
fn read_program(staged: &Path) -> io::Result<Vec<u8>> {
    if staged.extension().is_none_or(|e| e != "zip") {
        return fs::read(staged);
    }
    let mut archive = zip::ZipArchive::new(fs::File::open(staged)?)?;
    let mut bytes = Vec::new();
    archive.by_name("calvoscraft-launcher.exe")?.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Leaves it whole beside the one that is running, as `.new`. The result says how to recognise it.
fn unpack_program(staged: &Path, program: &Path) -> io::Result<Hash> {
    let bytes = read_program(staged)?;
    let new = with_suffix(program, "new");
    write_atomic(&new, &bytes, false)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755))?;
    }
    Ok(Hash::Sha256(hex::encode(Sha256::digest(&bytes))))
}

/// The version that waits as `.new`, and its hash: it is looked at again before using it.
static PREPARED: Mutex<Option<(String, Hash)>> = Mutex::new(None);

fn prepare_program(update: &Update, program: &Path) -> Result<(), String> {
    let mut prepared = PREPARED.lock().unwrap_or_else(|e| e.into_inner());
    let new = with_suffix(program, "new");
    if prepared.as_ref().is_some_and(|(version, hash)| *version == update.version && hash.matches_file(&new)) {
        return Ok(());
    }
    *prepared = None;
    let staged = update.staged();
    if !update.hash.matches_file(&staged) {
        return Err("La actualización no se ha descargado correctamente. Reinicia el launcher.".into());
    }
    let hash = unpack_program(&staged, program).map_err(|e| format!("No se ha podido instalar la actualización: {e}"))?;
    *prepared = Some((update.version.clone(), hash));
    Ok(())
}

/// Where the new version tells the one that opened it how far it has got: "started" and, with the window
/// already in view, "ready".
const SIGNAL_VAR: &str = "CALVOSCRAFT_AVISO";
static SIGNAL: OnceLock<PathBuf> = OnceLock::new();

const STARTED: &str = "started";
const READY: &str = "ready";

/// Whether another version of the launcher is waiting for this one.
pub fn note_started() -> bool {
    let Some(file) = std::env::var_os(SIGNAL_VAR).map(PathBuf::from) else {
        return false;
    };
    std::env::remove_var(SIGNAL_VAR); // The game does not need it
    let _ = write_atomic(&file, STARTED.as_bytes(), false);
    SIGNAL.set(file).is_ok()
}

pub fn note_ready() {
    if let Some(file) = SIGNAL.get() {
        let _ = write_atomic(file, READY.as_bytes(), false);
    }
}

/// Opens the new version and waits until its window is in view, so that there is always one.
/// If it does not even start, the error means that the previous one has to come back.
fn hand_over(open: &dyn Fn() -> Command, signal: &Path, limit: Duration) -> io::Result<()> {
    let _ = fs::remove_file(signal);
    let mut child: Child = open().env(SIGNAL_VAR, signal).spawn()?;
    let since = Instant::now();
    let outcome = loop {
        let ended = child.try_wait()?.is_some() || since.elapsed() > limit;
        let seen = fs::read_to_string(signal).unwrap_or_default();
        if seen == READY {
            break Ok(());
        }
        if ended {
            let _ = child.kill();
            let _ = child.wait();
            break if seen == STARTED {
                // It works, but not with this one open: it starts again and this one does not wait
                open().spawn().map(|_| ())
            } else {
                Err(io::Error::other("la versión nueva no ha arrancado"))
            };
        }
        std::thread::sleep(Duration::from_millis(40));
    };
    let _ = fs::remove_file(signal);
    outcome
}

/// Puts the new version in its place and opens it. If something fails, the previous one stays as it was.
fn install(program: &Path, open: &dyn Fn() -> Command, signal: &Path, limit: Duration) -> Result<(), String> {
    replace_program(&with_suffix(program, "new"), program)
        .map_err(|e| format!("No se ha podido instalar la actualización: {e}"))?;
    hand_over(open, signal, limit).map_err(|e| {
        restore_program(program);
        format!("No se ha podido iniciar la actualización. Se conserva la versión anterior: {e}")
    })
}

/// `window` is where the new one has to appear. It takes seconds: never in the thread of the window.
pub fn apply_update_and_restart(app: &AppHandle, update: &Update, window: Option<String>) -> Result<(), String> {
    let staged = update.staged();
    let Some(program) = own_program() else {
        if !update.hash.matches_file(&staged) {
            return Err("La actualización no se ha descargado correctamente. Reinicia el launcher.".into());
        }
        // macOS and the .deb package: the system installs them, with the player's permission
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        return Command::new(opener)
            .arg(&staged)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("No se ha podido abrir la actualización: {e}"));
    };
    prepare_program(update, &program)?;
    *PREPARED.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let open = || {
        let mut command = Command::new(&program);
        if let Some(window) = &window {
            command.env(crate::window::PLACE_VAR, window);
        }
        command
    };
    install(&program, &open, &with_suffix(&staged, "aviso"), Duration::from_secs(30))?;
    let _ = fs::remove_file(&staged);
    app.exit(0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> PathBuf {
        // Spaces, accents and apostrophes, as in many Windows user folders
        let dir = std::env::temp_dir().join(format!("José D'Artagnan {}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_new_program_takes_the_place_of_the_old_one() {
        let dir = folder();
        let program = dir.join("launcher.exe");
        let new = with_suffix(&program, "new");
        fs::write(&program, "vieja").unwrap();
        fs::write(with_suffix(&program, "old"), "anterior").unwrap();
        fs::write(&new, "nueva").unwrap();
        replace_program(&new, &program).unwrap();
        assert_eq!(fs::read(&program).unwrap(), b"nueva");
        restore_program(&program);
        assert_eq!(fs::read(&program).unwrap(), b"vieja");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn if_it_cannot_be_replaced_the_old_one_stays() {
        let dir = folder();
        let program = dir.join("launcher.exe");
        fs::write(&program, "vieja").unwrap();
        assert!(replace_program(&dir.join("no-existe"), &program).is_err());
        assert_eq!(fs::read(&program).unwrap(), b"vieja");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn only_the_right_file_with_a_hash_is_an_update() {
        let asset = |name: &str, digest: Option<&str>| GhAsset {
            name: name.into(),
            browser_download_url: format!("https://github.com/{name}"),
            digest: digest.map(Into::into),
        };
        let release = |assets| GhRelease { tag_name: "v1.2.0".into(), body: None, html_url: String::new(), assets };
        let setup = || asset("CalvosCraft.Launcher_1.2.0_x64-setup.exe", Some("sha256:aa"));
        let zip = "CalvosCraft-Launcher-Windows-Portable.zip";
        assert!(pick_update(&release(vec![setup()]), "Windows-Portable.zip").is_none());
        assert!(pick_update(&release(vec![setup(), asset(zip, None)]), "Windows-Portable.zip").is_none());
        let update = pick_update(&release(vec![setup(), asset(zip, Some("sha256:bb"))]), "Windows-Portable.zip").unwrap();
        assert_eq!((update.version.as_str(), update.name.as_str()), ("1.2.0", zip));
        assert!(is_newer("1.10.0", "1.9.9") && !is_newer("1.0.0", "1.0.0"));
    }

    #[test]
    fn a_page_is_only_for_its_program() {
        let found = |tags: &[&str], program: &str| {
            let refs: Vec<_> = tags.iter().map(|t| GhRef { name: format!("refs/tags/{t}") }).collect();
            newest_page(&refs, program).map(|(v, _)| v.to_string())
        };
        let tags = ["interfaz-1.4.0-1.4.9", "interfaz-1.4.0-1.4.10", "interfaz-1.5.0-1.5.1", "interfaz-1.4.0-beta.1-1.4.11", "v1.4.12"];
        assert_eq!(found(&tags, "1.4.0").unwrap(), "1.4.10");
        assert_eq!(found(&tags, "1.5.0").unwrap(), "1.5.1");
        assert_eq!(found(&tags, "1.4"), None);
        assert_eq!(found(&["interfaz-1.4.0-1.4.1-prueba"], "1.4.0"), None);
    }

    #[cfg(unix)]
    mod handover {
        use super::*;

        /// Two versions that are small scripts. The new one does what `script` says.
        fn versions(script: &str) -> (PathBuf, PathBuf) {
            let dir = folder();
            let program = dir.join("launcher");
            fs::write(&program, "vieja").unwrap();
            let staged = dir.join("nueva.AppImage");
            fs::write(&staged, format!("#!/bin/sh\n{script}\n")).unwrap();
            let hash = unpack_program(&staged, &program).unwrap();
            assert!(hash.matches_file(&with_suffix(&program, "new")));
            (dir, program)
        }

        fn run(program: &Path, millis: u64) -> Result<(), String> {
            let signal = with_suffix(program, "aviso");
            install(program, &|| Command::new(program), &signal, Duration::from_millis(millis))
        }

        #[test]
        fn it_waits_until_the_window_of_the_new_one_is_in_view() {
            let (dir, program) = versions("printf started > \"$CALVOSCRAFT_AVISO\"; sleep 0.4; printf ready > \"$CALVOSCRAFT_AVISO\"; sleep 1");
            let since = Instant::now();
            run(&program, 10_000).unwrap();
            assert!(since.elapsed() >= Duration::from_millis(400) && since.elapsed() < Duration::from_millis(1300));
            assert!(fs::read_to_string(&program).unwrap().contains("ready"));
            fs::remove_dir_all(dir).unwrap();
        }

        #[test]
        fn if_the_new_one_does_not_start_the_old_one_comes_back() {
            // It closes, it is not a program for this computer, or it hangs
            for script in ["exit 1", "sleep 30"] {
                let (dir, program) = versions(script);
                assert!(run(&program, 500).is_err());
                assert_eq!(fs::read(&program).unwrap(), b"vieja");
                fs::remove_dir_all(dir).unwrap();
            }
            let (dir, program) = versions("");
            fs::write(with_suffix(&program, "new"), [0u8; 64]).unwrap();
            assert!(run(&program, 500).is_err());
            assert_eq!(fs::read(&program).unwrap(), b"vieja");
            fs::remove_dir_all(dir).unwrap();
        }

        #[test]
        fn if_it_cannot_open_beside_the_old_one_it_opens_afterwards() {
            let (dir, program) = versions(
                "if [ -n \"$CALVOSCRAFT_AVISO\" ]; then printf started > \"$CALVOSCRAFT_AVISO\"; exit 1; fi; touch \"$0.abierta\"",
            );
            run(&program, 10_000).unwrap();
            std::thread::sleep(Duration::from_millis(400));
            assert!(with_suffix(&program, "abierta").exists());
            fs::remove_dir_all(dir).unwrap();
        }
    }
}
