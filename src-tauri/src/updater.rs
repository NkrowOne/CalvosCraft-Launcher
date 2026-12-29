use crate::config::UpdateChannel;
use crate::net::{download, with_suffix, Hash};
use reqwest::Client;
use semver::Version;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const REPO: &str = "NkrowOne/CalvosCraft-Launcher";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_notes: String,
    pub html_url: String,
}

/// A version found in GitHub, with the file for this computer.
#[derive(Debug, Clone)]
pub struct Update {
    version: String,
    name: String,
    url: String,
    hash: Hash,
}

impl Update {
    fn staged(&self) -> PathBuf {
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
    #[serde(default)]
    draft: bool,
    body: Option<String>,
    html_url: String,
    assets: Vec<GhAsset>,
}

#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
    /// "sha256:…", calculated by GitHub
    digest: Option<String>,
}

/// Only the launcher's own tags: `v1.2.0` or `v1.2.0-beta.1`. The modpack is published in the same place
/// with others.
fn tag_version(tag: &str) -> Option<Version> {
    let version = Version::parse(tag.strip_prefix('v')?).ok()?;
    let known = version.pre.is_empty() || version.pre.as_str().starts_with("beta.");
    (known && version.build.is_empty()).then_some(version)
}

fn is_newer(latest: &str, current: &str) -> bool {
    match (Version::parse(latest), Version::parse(current)) {
        (Ok(latest), Ok(current)) => latest > current,
        _ => false,
    }
}

/// The highest version, beta or not: whoever tests a beta also receives the stable version that follows it.
fn newest(releases: Vec<GhRelease>) -> Option<GhRelease> {
    releases
        .into_iter()
        .filter(|r| !r.draft)
        .filter_map(|r| Some((tag_version(&r.tag_name)?, r)))
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, r)| r)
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
    })
}

async fn find_release(client: &Client, channel: UpdateChannel) -> Result<Option<GhRelease>, String> {
    let failed = |e: String| format!("No se han podido comprobar las actualizaciones: {e}");
    // GitHub never gives a prerelease as the latest, so the stable channel cannot see the betas
    let path = match channel {
        UpdateChannel::Stable => "releases/latest",
        UpdateChannel::Beta => "releases?per_page=100",
    };
    let resp = client
        .get(format!("https://api.github.com/repos/{REPO}/{path}"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| failed(e.to_string()))?;
    if resp.status().as_u16() == 404 {
        return Ok(None);
    }
    if !resp.status().is_success() {
        return Err(failed(resp.status().to_string()));
    }
    match channel {
        UpdateChannel::Stable => resp.json().await.map(Some),
        UpdateChannel::Beta => resp.json().await.map(newest),
    }
    .map_err(|e| failed(e.to_string()))
}

pub async fn check_for_update(
    client: &Client,
    channel: UpdateChannel,
) -> Result<(LauncherUpdateInfo, Option<Update>), String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let Some(rel) = find_release(client, channel).await? else {
        let info = LauncherUpdateInfo {
            current_version: current.clone(),
            latest_version: current,
            update_available: false,
            release_notes: String::new(),
            html_url: format!("https://github.com/{REPO}/releases"),
        };
        return Ok((info, None));
    };

    let update = pick_update(&rel, asset_suffix()).filter(|u| is_newer(&u.version, &current));
    let info = LauncherUpdateInfo {
        current_version: current,
        latest_version: rel.tag_name.trim_start_matches('v').to_string(),
        update_available: update.is_some(),
        release_notes: rel.body.unwrap_or_default(),
        html_url: rel.html_url,
    };
    Ok((info, update))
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
    emit("ready", 1.0);
    Ok(())
}

/// Puts the new program in the place of the one that is running, which stays beside it as `.old`.
/// Windows does not allow a running program to be deleted, but it does allow it to be renamed.
fn replace_program(new: &Path, target: &Path) -> io::Result<()> {
    let old = with_suffix(target, "old");
    let _ = fs::remove_file(&old);
    fs::rename(target, &old)?;
    fs::rename(new, target).inspect_err(|_| {
        let _ = fs::rename(&old, target);
    })
}

fn restore_program(target: &Path) {
    let _ = fs::remove_file(target);
    let _ = fs::rename(with_suffix(target, "old"), target);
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
    for _ in 0..10 {
        if !old.exists() || fs::remove_file(&old).is_ok() {
            return;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}

/// Copies the program that comes in the update to `dest`: inside a ZIP in Windows, as it is in Linux.
fn unpack_program(staged: &Path, dest: &Path) -> io::Result<()> {
    if staged.extension().is_some_and(|e| e == "zip") {
        let mut archive = zip::ZipArchive::new(fs::File::open(staged)?)?;
        let mut entry = archive.by_name("calvoscraft-launcher.exe")?;
        io::copy(&mut entry, &mut fs::File::create(dest)?)?;
    } else {
        fs::copy(staged, dest)?;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dest, fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

pub fn apply_update_and_restart(app: &AppHandle, update: &Update) -> Result<(), String> {
    let staged = update.staged();
    if !update.hash.matches_file(&staged) {
        return Err("La actualización no se ha descargado correctamente. Reinicia el launcher.".into());
    }
    let Some(program) = own_program() else {
        // macOS and the .deb package: the system installs them, with the player's permission
        let opener = if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
        return Command::new(opener)
            .arg(&staged)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("No se ha podido abrir la actualización: {e}"));
    };
    let new = with_suffix(&program, "new");
    unpack_program(&staged, &new)
        .and_then(|_| replace_program(&new, &program))
        .map_err(|e| {
            let _ = fs::remove_file(&new);
            format!("No se ha podido instalar la actualización: {e}")
        })?;
    if let Err(e) = Command::new(&program).spawn() {
        restore_program(&program);
        return Err(format!("No se ha podido iniciar la actualización. Se conserva la versión anterior: {e}"));
    }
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
        let release = |assets| GhRelease { tag_name: "v1.2.0".into(), draft: false, body: None, html_url: String::new(), assets };
        let setup = || asset("CalvosCraft.Launcher_1.2.0_x64-setup.exe", Some("sha256:aa"));
        let zip = "CalvosCraft-Launcher-Windows-Portable.zip";
        assert!(pick_update(&release(vec![setup()]), "Windows-Portable.zip").is_none());
        assert!(pick_update(&release(vec![setup(), asset(zip, None)]), "Windows-Portable.zip").is_none());
        let update = pick_update(&release(vec![setup(), asset(zip, Some("sha256:bb"))]), "Windows-Portable.zip").unwrap();
        assert_eq!((update.version.as_str(), update.name.as_str()), ("1.2.0", zip));
        assert!(is_newer("1.10.0", "1.9.9") && !is_newer("1.0.0", "1.0.0"));
    }

    #[test]
    fn the_beta_channel_takes_the_highest_version_of_the_launcher() {
        let release = |tag: &str, draft| GhRelease {
            tag_name: tag.into(),
            draft,
            body: None,
            html_url: String::new(),
            assets: vec![],
        };
        let found = |tags: &[&str]| newest(tags.iter().map(|t| release(t, false)).collect()).map(|r| r.tag_name);
        assert_eq!(found(&["modpack-9.0.0", "v1.1.0", "v1.2.0-beta.2", "v1.2.0-beta.10"]).unwrap(), "v1.2.0-beta.10");
        assert_eq!(found(&["v1.2.0-beta.2", "v1.2.0", "v1.1.5"]).unwrap(), "v1.2.0");
        assert_eq!(found(&["modpack-9.0.0", "v3", "v3.0.0-modpack"]), None);
        assert!(newest(vec![release("v2.0.0", true)]).is_none());
        // On returning to the stable channel the beta stays until something newer comes out
        assert!(!is_newer("1.1.0", "1.2.0-beta.1") && is_newer("1.2.0", "1.2.0-beta.1"));
    }
}
