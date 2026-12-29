use futures_util::StreamExt;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter};

const REPO: &str = "NkrowOne/CalvosCraft-Launcher";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherUpdateInfo {
    pub current_version: String,
    pub latest_version: String,
    pub update_available: bool,
    pub release_notes: String,
    pub download_url: Option<String>,
    pub asset_name: Option<String>,
    pub html_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct UpdaterProgress {
    pub status: String, // "downloading" | "ready" | "error"
    pub version: String,
    pub message: String,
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
struct GhAsset {
    name: String,
    browser_download_url: String,
}

fn parse_semver(v: &str) -> (u32, u32, u32) {
    let clean = v.trim().trim_start_matches('v').split('-').next().unwrap_or("0.0.0");
    let mut parts = clean.split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

fn is_newer(latest: &str, current: &str) -> bool {
    parse_semver(latest) > parse_semver(current)
}

fn pick_asset(assets: &[GhAsset]) -> Option<&GhAsset> {
    if cfg!(target_os = "windows") {
        assets
            .iter()
            .find(|a| a.name.ends_with("Windows-Portable.zip"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".exe")))
    } else if cfg!(target_os = "macos") {
        assets.iter().find(|a| a.name.ends_with(".dmg"))
    } else {
        assets
            .iter()
            .find(|a| a.name.ends_with(".AppImage"))
            .or_else(|| assets.iter().find(|a| a.name.ends_with(".deb")))
    }
}

pub async fn check_for_update(client: &Client) -> Result<LauncherUpdateInfo, String> {
    let current = env!("CARGO_PKG_VERSION").to_string();
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let resp = client
        .get(&url)
        .header("User-Agent", format!("CalvosCraft-Launcher/{current}"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| format!("No se pudo comprobar actualizaciones: {e}"))?;

    if resp.status().as_u16() == 404 {
        return Ok(LauncherUpdateInfo {
            current_version: current.clone(),
            latest_version: current,
            update_available: false,
            release_notes: String::new(),
            download_url: None,
            asset_name: None,
            html_url: format!("https://github.com/{REPO}/releases"),
        });
    }

    if !resp.status().is_success() {
        return Err(format!("GitHub devolvió HTTP {}", resp.status()));
    }

    let rel: GhRelease = resp
        .json()
        .await
        .map_err(|e| format!("Error leyendo release de GitHub: {e}"))?;

    let latest = rel.tag_name.trim_start_matches('v').to_string();
    let update_available = is_newer(&latest, &current);
    let asset = pick_asset(&rel.assets);

    Ok(LauncherUpdateInfo {
        current_version: current,
        latest_version: latest,
        update_available,
        release_notes: rel.body.unwrap_or_default(),
        download_url: asset.map(|a| a.browser_download_url.clone()),
        asset_name: asset.map(|a| a.name.clone()),
        html_url: rel.html_url,
    })
}

pub fn staged_update_dir() -> PathBuf {
    let dir = crate::config::data_dir().join("updates");
    let _ = fs::create_dir_all(&dir);
    dir
}

/// Downloads the latest release asset to the local updates folder and emits live progress.
pub async fn download_update(
    app: &AppHandle,
    client: &Client,
    info: &LauncherUpdateInfo,
) -> Result<PathBuf, String> {
    let download_url = info
        .download_url
        .as_deref()
        .ok_or_else(|| "Esta release no tiene instalador para tu sistema operativo.".to_string())?;
    let asset_name = info
        .asset_name
        .as_deref()
        .unwrap_or("CalvosCraft-Launcher-update.bin");

    let dest = staged_update_dir().join(format!("{}-{}", info.latest_version, asset_name));

    let emit = |status: &str, message: &str, percent: f32| {
        let _ = app.emit(
            "launcher-update-progress",
            UpdaterProgress {
                status: status.to_string(),
                version: info.latest_version.clone(),
                message: message.to_string(),
                percent,
            },
        );
    };

    if dest.is_file() && fs::metadata(&dest).map(|m| m.len() > 100_000).unwrap_or(false) {
        emit(
            "ready",
            &format!("CalvosCraft Launcher v{} descargado y listo", info.latest_version),
            1.0,
        );
        return Ok(dest);
    }

    emit(
        "downloading",
        &format!("Descargando CalvosCraft Launcher v{}...", info.latest_version),
        0.05,
    );

    let resp = client
        .get(download_url)
        .header("User-Agent", "CalvosCraft-Launcher-Updater")
        .send()
        .await
        .map_err(|e| format!("Error descargando actualización: {e}"))?
        .error_for_status()
        .map_err(|e| format!("Error HTTP descargando actualización: {e}"))?;

    let total = resp.content_length().unwrap_or(10_000_000) as f32;
    let partial = dest.with_extension("part");
    let mut file = File::create(&partial).map_err(|e| e.to_string())?;
    let mut downloaded = 0.0f32;
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let data = chunk.map_err(|e| format!("Error durante la descarga: {e}"))?;
        file.write_all(&data).map_err(|e| e.to_string())?;
        downloaded += data.len() as f32;
        let pct = (downloaded / total).clamp(0.05, 0.98);
        emit(
            "downloading",
            &format!(
                "Descargando CalvosCraft Launcher v{} ({:.0}%)...",
                info.latest_version,
                pct * 100.0
            ),
            pct,
        );
    }
    drop(file);
    fs::rename(&partial, &dest).map_err(|e| e.to_string())?;

    emit(
        "ready",
        &format!("CalvosCraft Launcher v{} listo para reiniciar", info.latest_version),
        1.0,
    );
    Ok(dest)
}

/// Applies the downloaded update atomically and restarts the launcher.
pub fn apply_update_and_restart(app: &AppHandle, staged_file: &PathBuf) -> Result<(), String> {
    if !staged_file.is_file() {
        return Err("No se encontró el archivo de actualización descargado.".into());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        use std::process::Command;

        let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let install_dir = current_exe
            .parent()
            .ok_or_else(|| "No se pudo determinar la carpeta del ejecutable".to_string())?;
        let name = staged_file
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("");

        if name.ends_with(".zip") {
            let new_exe = install_dir.join("calvoscraft-launcher.exe.new");
            let f = File::open(staged_file).map_err(|e| e.to_string())?;
            let mut archive = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
            let mut extracted = false;
            for i in 0..archive.len() {
                let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
                if entry.name().to_lowercase().ends_with(".exe") {
                    let mut out = File::create(&new_exe).map_err(|e| e.to_string())?;
                    std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
                    extracted = true;
                    break;
                }
            }
            if !extracted {
                return Err("El paquete de actualización no contiene el ejecutable.".into());
            }

            let pid = std::process::id();
            let script_path = staged_update_dir().join("apply_update.ps1");
            let script = format!(
                "Wait-Process -Id {pid} -ErrorAction SilentlyContinue\n\
                 Start-Sleep -Milliseconds 400\n\
                 Unblock-File -LiteralPath '{}' -ErrorAction SilentlyContinue\n\
                 Move-Item -LiteralPath '{}' -Destination '{}' -Force\n\
                 Start-Process -FilePath '{}' -WorkingDirectory '{}'\n\
                 Remove-Item -LiteralPath '{}' -Force -ErrorAction SilentlyContinue\n",
                new_exe.display(),
                new_exe.display(),
                current_exe.display(),
                current_exe.display(),
                install_dir.display(),
                staged_file.display()
            );
            fs::write(&script_path, script).map_err(|e| e.to_string())?;

            // CREATE_NO_WINDOW = 0x08000000
            Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-WindowStyle",
                    "Hidden",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-File",
                    &script_path.to_string_lossy(),
                ])
                .creation_flags(0x0800_0000)
                .spawn()
                .map_err(|e| format!("No se pudo lanzar el actualizador: {e}"))?;

            app.exit(0);
            return Ok(());
        } else {
            // NSIS .exe installer fallback
            Command::new(staged_file)
                .spawn()
                .map_err(|e| format!("No se pudo abrir el instalador: {e}"))?;
            app.exit(0);
            return Ok(());
        }
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        use std::process::Command;

        if let Ok(appimage_path) = std::env::var("APPIMAGE") {
            let target = PathBuf::from(&appimage_path);
            let backup = target.with_extension("AppImage.old");
            let _ = fs::rename(&target, &backup);
            fs::copy(staged_file, &target).map_err(|e| e.to_string())?;
            if let Ok(meta) = fs::metadata(&target) {
                let mut perms = meta.permissions();
                perms.set_mode(0o755);
                let _ = fs::set_permissions(&target, perms);
            }
            let _ = fs::remove_file(&backup);
            let _ = fs::remove_file(staged_file);
            Command::new(&target)
                .spawn()
                .map_err(|e| format!("No se pudo reiniciar el launcher: {e}"))?;
            app.exit(0);
            return Ok(());
        }
        let _ = Command::new("xdg-open").arg(staged_file).spawn();
        Ok(())
    }

    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(staged_file).spawn();
        Ok(())
    }
}
