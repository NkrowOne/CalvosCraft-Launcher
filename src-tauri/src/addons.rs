use crate::config::{game_dir, LauncherData, DEFAULT_MC_VERSION};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledAddon {
    pub filename: String,
    pub path: String,
    pub size_bytes: u64,
    pub active: bool,
    pub managed_by_modpack: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModrinthSearchItem {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    pub author: String,
    pub downloads: u64,
    pub icon_url: Option<String>,
    pub project_type: String,
}

fn dir_for_kind(kind: &str) -> Result<PathBuf, String> {
    let sub = match kind {
        "shader" => "shaderpacks",
        "resourcepack" => "resourcepacks",
        "mod" => "mods",
        _ => return Err(format!("Tipo de complemento no válido: {kind}")),
    };
    let dir = game_dir().join(sub);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

pub fn get_active_shader() -> Option<String> {
    let props = game_dir().join("config/iris.properties");
    let content = fs::read_to_string(props).ok()?;
    for line in content.lines() {
        if let Some(val) = line.strip_prefix("shaderPack=") {
            let trimmed = val.trim();
            if !trimmed.is_empty() && trimmed != "(off)" {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

pub fn set_active_shader(filename: Option<&str>) -> Result<(), String> {
    let cfg_dir = game_dir().join("config");
    fs::create_dir_all(&cfg_dir).map_err(|e| e.to_string())?;
    let props_path = cfg_dir.join("iris.properties");

    let mut lines: Vec<String> = if let Ok(raw) = fs::read_to_string(&props_path) {
        raw.lines().map(|l| l.to_string()).collect()
    } else {
        vec!["# Iris Shaders config managed by CalvosCraft Launcher".to_string()]
    };

    let target_pack = filename.unwrap_or("(off)");
    let enabled = filename.is_some();

    let mut found_pack = false;
    let mut found_enable = false;
    for line in &mut lines {
        if line.starts_with("shaderPack=") {
            *line = format!("shaderPack={target_pack}");
            found_pack = true;
        } else if line.starts_with("enableShaders=") {
            *line = format!("enableShaders={enabled}");
            found_enable = true;
        }
    }
    if !found_pack {
        lines.push(format!("shaderPack={target_pack}"));
    }
    if !found_enable {
        lines.push(format!("enableShaders={enabled}"));
    }

    fs::write(&props_path, lines.join("\n") + "\n")
        .map_err(|e| format!("Error guardando configuración de Iris: {e}"))
}

pub fn list_installed_addons(kind: &str, state: &LauncherData) -> Result<Vec<InstalledAddon>, String> {
    let dir = dir_for_kind(kind)?;
    let active_shader = if kind == "shader" {
        get_active_shader()
    } else {
        None
    };

    let managed_set: HashSet<String> = state
        .managed_modpack_files
        .iter()
        .filter_map(|p| Path::new(p).file_name().and_then(|n| n.to_str()).map(|s| s.to_string()))
        .collect();

    let mut items = Vec::new();
    let entries = fs::read_dir(&dir).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let filename = entry.file_name().to_string_lossy().to_string();
        if filename.ends_with(".txt") || filename.starts_with('.') {
            continue;
        }
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let active = match kind {
            "shader" => active_shader.as_deref() == Some(&filename),
            "mod" => filename.ends_with(".jar"),
            _ => true,
        };
        let managed = kind == "mod" && managed_set.contains(&filename);
        items.push(InstalledAddon {
            filename,
            path: path.to_string_lossy().to_string(),
            size_bytes,
            active,
            managed_by_modpack: managed,
        });
    }

    items.sort_by(|a, b| {
        b.managed_by_modpack
            .cmp(&a.managed_by_modpack)
            .then(a.filename.to_lowercase().cmp(&b.filename.to_lowercase()))
    });
    Ok(items)
}

pub fn import_local_addon(kind: &str, source_path: &str) -> Result<InstalledAddon, String> {
    let src = Path::new(source_path);
    if !src.is_file() {
        return Err("El archivo seleccionado no existe.".into());
    }
    let filename = src
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "Nombre de archivo inválido.".to_string())?
        .to_string();

    let dest = dir_for_kind(kind)?.join(&filename);
    fs::copy(src, &dest).map_err(|e| format!("No se pudo copiar el archivo: {e}"))?;
    let size_bytes = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);

    if kind == "shader" {
        let _ = set_active_shader(Some(&filename));
    }

    Ok(InstalledAddon {
        filename,
        path: dest.to_string_lossy().to_string(),
        size_bytes,
        active: true,
        managed_by_modpack: false,
    })
}

pub fn delete_addon(kind: &str, filename: &str, state: &LauncherData) -> Result<(), String> {
    if filename.contains('/') || filename.contains('\\') || filename.contains("..") {
        return Err("Nombre de archivo no permitido.".into());
    }
    if kind == "mod" {
        let is_managed = state.managed_modpack_files.iter().any(|p| {
            Path::new(p)
                .file_name()
                .and_then(|n| n.to_str())
                == Some(filename)
        });
        if is_managed {
            return Err("Este mod forma parte del modpack oficial de CalvosCraft y no se puede borrar.".into());
        }
    }

    let path = dir_for_kind(kind)?.join(filename);
    if path.is_file() {
        fs::remove_file(&path).map_err(|e| format!("No se pudo eliminar: {e}"))?;
    }
    if kind == "shader" && get_active_shader().as_deref() == Some(filename) {
        let _ = set_active_shader(None);
    }
    Ok(())
}

pub async fn search_modrinth(
    client: &Client,
    kind: &str,
    query: &str,
) -> Result<Vec<ModrinthSearchItem>, String> {
    let facets = match kind {
        "shader" => r#"[["project_type:shader"],["categories:iris"]]"#,
        "resourcepack" => r#"[["project_type:resourcepack"]]"#,
        "mod" => {
            // Only client-side Fabric mods so they never break compatibility with the server!
            r#"[["project_type:mod"],["categories:fabric"],["client_side:required","client_side:optional"],["server_side:unsupported","server_side:optional"]]"#
        }
        _ => return Err("Tipo no soportado".into()),
    };

    let url = format!(
        "https://api.modrinth.com/v2/search?query={}&facets={}&limit=16&index=downloads",
        urlencoding::encode(query),
        urlencoding::encode(facets)
    );

    let resp: serde_json::Value = client
        .get(&url)
        .header("User-Agent", "CalvosCraft-Launcher/1.0 (https://calvos.gg)")
        .send()
        .await
        .map_err(|e| format!("Error buscando en Modrinth: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Respuesta inválida de Modrinth: {e}"))?;

    let hits = resp["hits"].as_array().cloned().unwrap_or_default();
    let items = hits
        .into_iter()
        .filter_map(|h| {
            Some(ModrinthSearchItem {
                project_id: h["project_id"].as_str()?.to_string(),
                slug: h["slug"].as_str()?.to_string(),
                title: h["title"].as_str()?.to_string(),
                description: h["description"].as_str().unwrap_or("").to_string(),
                author: h["author"].as_str().unwrap_or("Desconocido").to_string(),
                downloads: h["downloads"].as_u64().unwrap_or(0),
                icon_url: h["icon_url"].as_str().map(|s| s.to_string()),
                project_type: kind.to_string(),
            })
        })
        .collect();

    Ok(items)
}

pub async fn install_modrinth_project(
    client: &Client,
    kind: &str,
    project_id: &str,
) -> Result<InstalledAddon, String> {
    let url = format!(
        "https://api.modrinth.com/v2/project/{}/version",
        urlencoding::encode(project_id)
    );

    let versions: Vec<serde_json::Value> = client
        .get(&url)
        .header("User-Agent", "CalvosCraft-Launcher/1.0 (https://calvos.gg)")
        .send()
        .await
        .map_err(|e| format!("Error consultando versiones en Modrinth: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Respuesta inválida de versiones: {e}"))?;

    // Prefer exact MC version (26.3) + loader (iris/fabric), otherwise fall back to latest compatible
    let chosen = versions
        .iter()
        .find(|v| {
            let mc_ok = v["game_versions"]
                .as_array()
                .map(|a| a.iter().any(|x| x.as_str() == Some(DEFAULT_MC_VERSION)))
                .unwrap_or(false);
            let loader_ok = match kind {
                "mod" => v["loaders"]
                    .as_array()
                    .map(|a| a.iter().any(|x| x.as_str() == Some("fabric")))
                    .unwrap_or(false),
                "shader" => v["loaders"]
                    .as_array()
                    .map(|a| a.iter().any(|x| x.as_str() == Some("iris")))
                    .unwrap_or(true),
                _ => true,
            };
            mc_ok && loader_ok
        })
        .or_else(|| {
            if kind == "mod" {
                None // Never install an incompatible MC version mod!
            } else {
                versions.first() // Shaders & resourcepacks are usually version-agnostic
            }
        })
        .ok_or_else(|| {
            format!("No hay versión compatible con Minecraft {DEFAULT_MC_VERSION} para este complemento.")
        })?;

    let files = chosen["files"]
        .as_array()
        .ok_or_else(|| "La versión no tiene archivos descargables.".to_string())?;
    let primary = files
        .iter()
        .find(|f| f["primary"].as_bool() == Some(true))
        .or_else(|| files.first())
        .ok_or_else(|| "Archivo principal no encontrado.".to_string())?;

    let dl_url = primary["url"]
        .as_str()
        .ok_or_else(|| "Sin URL de descarga".to_string())?;
    let filename = primary["filename"]
        .as_str()
        .ok_or_else(|| "Sin nombre de archivo".to_string())?
        .to_string();

    let bytes = client
        .get(dl_url)
        .header("User-Agent", "CalvosCraft-Launcher/1.0 (https://calvos.gg)")
        .send()
        .await
        .map_err(|e| format!("Error descargando {filename}: {e}"))?
        .bytes()
        .await
        .map_err(|e| format!("Error leyendo descarga: {e}"))?;

    let dest = dir_for_kind(kind)?.join(&filename);
    fs::write(&dest, &bytes).map_err(|e| format!("Error guardando {filename}: {e}"))?;

    if kind == "shader" {
        let _ = set_active_shader(Some(&filename));
    }

    Ok(InstalledAddon {
        filename,
        path: dest.to_string_lossy().to_string(),
        size_bytes: bytes.len() as u64,
        active: true,
        managed_by_modpack: false,
    })
}
