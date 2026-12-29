use crate::config::runtime_dir;
use futures_util::StreamExt;
use reqwest::Client;
use serde::Deserialize;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
struct AdoptiumAsset {
    binary: AdoptiumBinary,
}

#[derive(Debug, Deserialize)]
struct AdoptiumBinary {
    package: AdoptiumPackage,
}

#[derive(Debug, Clone, Deserialize)]
struct AdoptiumPackage {
    link: String,
    name: String,
}

fn find_java_binary(root: &Path) -> Option<PathBuf> {
    let bin_name = if cfg!(target_os = "windows") {
        "javaw.exe"
    } else {
        "java"
    };

    // Direct or nested inside Adoptium jdk-25... folder
    let candidates = [
        root.join("bin").join(bin_name),
        root.join("Contents/Home/bin").join(bin_name),
    ];
    for c in &candidates {
        if c.is_file() {
            return Some(c.clone());
        }
    }

    if let Ok(entries) = fs::read_dir(root) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                for sub in ["bin", "Contents/Home/bin"] {
                    let cand = p.join(sub).join(bin_name);
                    if cand.is_file() {
                        return Some(cand);
                    }
                }
            }
        }
    }
    None
}

pub async fn ensure_java_25<F>(
    client: &Client,
    override_path: Option<&str>,
    on_progress: F,
) -> Result<PathBuf, String>
where
    F: Fn(&str, f32),
{
    if let Some(custom) = override_path {
        let trimmed = custom.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_file() {
                return Ok(p);
            }
        }
    }

    let jre_root = runtime_dir().join("java-25");
    if let Some(existing) = find_java_binary(&jre_root) {
        return Ok(existing);
    }

    on_progress("Buscando Java 25 (Adoptium Temurin)...", 0.05);

    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    };

    let arch = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x64"
    };

    let api_url = format!(
        "https://api.adoptium.net/v3/assets/latest/25/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse"
    );

    let assets: Vec<AdoptiumAsset> = client
        .get(&api_url)
        .header("User-Agent", "CalvosCraft-Launcher/1.0")
        .send()
        .await
        .map_err(|e| format!("No se pudo consultar Adoptium para Java 25: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Respuesta inválida de Adoptium: {e}"))?;

    let pkg = assets
        .first()
        .ok_or_else(|| "No hay paquete de Java 25 disponible para tu sistema".to_string())?
        .binary
        .package
        .clone();

    on_progress(&format!("Descargando Java 25 ({})...", pkg.name), 0.15);

    let archive_path = runtime_dir().join(&pkg.name);
    let resp = client
        .get(&pkg.link)
        .header("User-Agent", "CalvosCraft-Launcher/1.0")
        .send()
        .await
        .map_err(|e| format!("Error descargando Java 25: {e}"))?;

    let total = resp.content_length().unwrap_or(50_000_000) as f32;
    let mut downloaded: f32 = 0.0;
    let mut file = File::create(&archive_path)
        .map_err(|e| format!("No se pudo crear archivo temporal de Java: {e}"))?;

    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let data = chunk.map_err(|e| format!("Error en descarga de Java 25: {e}"))?;
        file.write_all(&data)
            .map_err(|e| format!("Error escribiendo Java 25: {e}"))?;
        downloaded += data.len() as f32;
        let pct = 0.15 + (downloaded / total).min(1.0) * 0.65;
        on_progress("Descargando Java 25...", pct);
    }
    drop(file);

    on_progress("Extrayendo Java 25...", 0.85);
    let _ = fs::remove_dir_all(&jre_root);
    fs::create_dir_all(&jre_root).map_err(|e| format!("No se pudo crear carpeta de Java: {e}"))?;

    if pkg.name.ends_with(".zip") {
        let f = File::open(&archive_path).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(f).map_err(|e| e.to_string())?;
        zip.extract(&jre_root)
            .map_err(|e| format!("Error extrayendo ZIP de Java 25: {e}"))?;
    } else {
        let f = File::open(&archive_path).map_err(|e| e.to_string())?;
        let gz = flate2::read::GzDecoder::new(f);
        let mut archive = tar::Archive::new(gz);
        archive
            .unpack(&jre_root)
            .map_err(|e| format!("Error extrayendo tar.gz de Java 25: {e}"))?;
    }

    let _ = fs::remove_file(&archive_path);

    let bin = find_java_binary(&jre_root)
        .ok_or_else(|| "Se extrajo Java 25 pero no se encontró el ejecutable".to_string())?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = fs::metadata(&bin) {
            let mut perms = meta.permissions();
            perms.set_mode(0o755);
            let _ = fs::set_permissions(&bin, perms);
        }
    }

    on_progress("Java 25 listo", 1.0);
    Ok(bin)
}
