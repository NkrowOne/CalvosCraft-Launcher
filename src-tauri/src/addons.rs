use crate::config::{game_dir, safe_join, LauncherData, DEFAULT_MC_VERSION};
use crate::net::{download, get_json, Hash};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha512};
use std::collections::{HashMap, HashSet, VecDeque};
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
        .map_err(|e| format!("No se ha podido guardar la configuración de los shaders: {e}"))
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
        return Err("El archivo no existe.".into());
    }
    let filename = src
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "El nombre del archivo no es válido.".to_string())?
        .to_string();

    let dest = dir_for_kind(kind)?.join(&filename);
    fs::copy(src, &dest).map_err(|e| format!("No se ha podido copiar el archivo: {e}"))?;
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
        return Err("El nombre del archivo no es válido.".into());
    }
    if kind == "mod" {
        let is_managed = state.managed_modpack_files.iter().any(|p| {
            Path::new(p)
                .file_name()
                .and_then(|n| n.to_str())
                == Some(filename)
        });
        if is_managed {
            return Err("Este mod forma parte de CalvosCraft y no se puede eliminar.".into());
        }
    }

    let path = dir_for_kind(kind)?.join(filename);
    if path.is_file() {
        fs::remove_file(&path).map_err(|e| format!("No se ha podido eliminar el archivo: {e}"))?;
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

    let resp: Value = get_json(client, &url, "el catálogo de Modrinth").await?;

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

const MODRINTH: &str = "https://api.modrinth.com/v2";

#[derive(Debug, Clone, Serialize)]
pub struct AddonImage {
    pub small: String,
    pub large: String,
    pub title: Option<String>,
}

/// The page of an addon: what its author says about it and its pictures
#[derive(Debug, Clone, Serialize)]
pub struct AddonPage {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    pub description: String,
    /// Markdown with HTML written by the author: it has to be cleaned before showing it
    pub body: String,
    pub downloads: u64,
    /// Modrinth has no ratings: this is the closest to them
    pub followers: u64,
    pub icon_url: Option<String>,
    pub updated: Option<String>,
    pub images: Vec<AddonImage>,
    pub url: String,
}

fn page_from(project: &Value) -> Option<AddonPage> {
    let text = |v: &Value| v.as_str().map(Into::into);
    let mut gallery: Vec<&Value> = project["gallery"].as_array().into_iter().flatten().collect();
    gallery.sort_by_key(|i| (i["featured"] != true, i["ordering"].as_i64().unwrap_or(0)));
    let slug: String = text(&project["slug"])?;
    Some(AddonPage {
        project_id: text(&project["id"])?,
        title: text(&project["title"])?,
        description: text(&project["description"]).unwrap_or_default(),
        body: text(&project["body"]).unwrap_or_default(),
        downloads: project["downloads"].as_u64().unwrap_or(0),
        followers: project["followers"].as_u64().unwrap_or(0),
        icon_url: text(&project["icon_url"]),
        updated: text(&project["updated"]),
        images: gallery
            .into_iter()
            .filter_map(|i| {
                let small: String = text(&i["url"])?;
                Some(AddonImage { large: text(&i["raw_url"]).unwrap_or_else(|| small.clone()), small, title: text(&i["title"]) })
            })
            .collect(),
        url: format!("https://modrinth.com/{}/{slug}", project["project_type"].as_str().unwrap_or("project")),
        slug,
    })
}

pub async fn addon_page(client: &Client, project_id: &str) -> Result<AddonPage, String> {
    let url = format!("{MODRINTH}/project/{}", urlencoding::encode(project_id));
    let project: Value = get_json(client, &url, "la página en Modrinth").await?;
    page_from(&project).ok_or_else(|| "La respuesta de Modrinth no es válida.".into())
}

/// The page of a file that is already installed. Modrinth recognises it by its hash, not by its name.
pub async fn installed_addon_page(client: &Client, kind: &str, filename: &str) -> Result<AddonPage, String> {
    let bytes = fs::read(safe_join(&dir_for_kind(kind)?, filename)?).map_err(|e| format!("No se ha podido leer el archivo: {e}"))?;
    let hash = hex::encode(Sha512::digest(bytes));
    let fail = |e: reqwest::Error| format!("No se ha podido conectar con Modrinth: {e}");
    let answer = client
        .get(format!("{MODRINTH}/version_file/{hash}?algorithm=sha512"))
        .send()
        .await
        .map_err(fail)?;
    if answer.status().as_u16() == 404 {
        return Err("Este archivo no está en Modrinth, así que no tiene página.".into());
    }
    let version: Value = answer.error_for_status().map_err(fail)?.json().await.map_err(fail)?;
    addon_page(client, version["project_id"].as_str().ok_or("La respuesta de Modrinth no es válida.")?).await
}

fn lists(version: &Value, field: &str, wanted: &str) -> bool {
    version[field].as_array().is_some_and(|all| all.iter().any(|x| x == wanted))
}

/// The newest version for our Minecraft. Mods have to be exact; shaders and textures usually work with any.
fn choose_version<'a>(versions: &'a [Value], kind: &str, minecraft: &str) -> Option<&'a Value> {
    let loader = match kind {
        "mod" => Some("fabric"),
        "shader" => Some("iris"),
        _ => None,
    };
    let exact = versions
        .iter()
        .find(|v| lists(v, "game_versions", minecraft) && loader.is_none_or(|l| lists(v, "loaders", l)));
    exact.or_else(|| versions.first().filter(|_| kind != "mod"))
}

/// Mods published for several loaders also list what they need on the others, such as Kotlin for Forge.
fn for_fabric(versions: &[Value]) -> bool {
    versions.iter().any(|v| lists(v, "loaders", "fabric"))
}

/// The projects a version cannot work without.
fn required_projects(version: &Value) -> Vec<String> {
    let dependencies = version["dependencies"].as_array().into_iter().flatten();
    dependencies
        .filter(|d| d["dependency_type"] == "required")
        .filter_map(|d| d["project_id"].as_str().map(Into::into))
        .collect()
}

/// Modrinth recognises the files by their hash, so it also knows the ones of the modpack.
async fn installed_projects(client: &Client) -> Result<HashSet<String>, String> {
    let mut hashes = Vec::new();
    for entry in fs::read_dir(dir_for_kind("mod")?).map_err(|e| e.to_string())?.flatten() {
        if entry.path().extension().is_some_and(|e| e == "jar") {
            let bytes = fs::read(entry.path()).map_err(|e| e.to_string())?;
            hashes.push(hex::encode(Sha512::digest(bytes)));
        }
    }
    let fail = |e: reqwest::Error| format!("No se han podido consultar los mods instalados: {e}");
    let known: HashMap<String, Value> = client
        .post(format!("{MODRINTH}/version_files"))
        .json(&serde_json::json!({"hashes": hashes, "algorithm": "sha512"}))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(fail)?
        .json()
        .await
        .map_err(fail)?;
    Ok(known.values().filter_map(|v| v["project_id"].as_str().map(Into::into)).collect())
}

struct AddonFile {
    url: String,
    filename: String,
    hash: Hash,
}

fn main_file(version: &Value) -> Option<AddonFile> {
    let files = version["files"].as_array()?;
    let file = files.iter().find(|f| f["primary"] == true).or_else(|| files.first())?;
    Some(AddonFile {
        url: file["url"].as_str()?.into(),
        filename: file["filename"].as_str()?.into(),
        hash: Hash::Sha512(file["hashes"]["sha512"].as_str()?.into()),
    })
}

/// Installs an addon and, if it is a mod, the ones it needs. The first of the list is the one asked for.
pub async fn install_modrinth_project(
    client: &Client,
    kind: &str,
    project_id: &str,
    state: &LauncherData,
) -> Result<Vec<InstalledAddon>, String> {
    let dir = dir_for_kind(kind)?;
    let minecraft = state.installed_minecraft.as_deref().unwrap_or(DEFAULT_MC_VERSION);
    let mut known = HashSet::new();
    if kind == "mod" {
        known = installed_projects(client).await?;
        if known.contains(project_id) {
            return Err("Este mod ya está instalado.".into());
        }
    }

    // First everything is chosen, so that a mod is never left without what it needs
    known.insert(project_id.to_string());
    let mut pending = VecDeque::from([project_id.to_string()]);
    let mut files: Vec<AddonFile> = Vec::new();
    while let Some(project) = pending.pop_front() {
        let url = format!("{MODRINTH}/project/{}/version", urlencoding::encode(&project));
        let versions: Vec<Value> = get_json(client, &url, "Modrinth").await?;
        if project != project_id && !for_fabric(&versions) {
            continue;
        }
        let version = choose_version(&versions, kind, minecraft).ok_or_else(|| {
            if project == project_id {
                format!("No hay ninguna versión para Minecraft {minecraft}.")
            } else {
                format!("Este mod depende de otro que no está disponible para Minecraft {minecraft}.")
            }
        })?;
        files.push(main_file(version).ok_or("Modrinth no ofrece ningún archivo para descargar.")?);
        if kind == "mod" {
            pending.extend(required_projects(version).into_iter().filter(|p| known.insert(p.clone())));
        }
    }

    let mut installed = Vec::new();
    for file in files.into_iter().rev() {
        let dest = safe_join(&dir, &file.filename)?;
        download(client, &file.url, &dest, Some(&file.hash), &|_| {}).await?;
        installed.insert(
            0,
            InstalledAddon {
                path: dest.to_string_lossy().to_string(),
                size_bytes: fs::metadata(&dest).map(|m| m.len()).unwrap_or(0),
                filename: file.filename,
                active: true,
                managed_by_modpack: false,
            },
        );
    }
    if kind == "shader" {
        let _ = set_active_shader(Some(&installed[0].filename));
    }
    Ok(installed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_mod_is_never_installed_for_another_minecraft() {
        let versions = [
            json!({"game_versions": ["26.4"], "loaders": ["fabric"]}),
            json!({"game_versions": ["26.3"], "loaders": ["neoforge"]}),
            json!({"game_versions": ["26.2", "26.3"], "loaders": ["fabric", "quilt"], "id": "buena"}),
        ];
        assert_eq!(choose_version(&versions, "mod", "26.3").unwrap()["id"], "buena");
        assert!(choose_version(&versions[..2], "mod", "26.3").is_none());
        assert!(choose_version(&versions[..2], "shader", "26.3").is_some());
    }

    #[test]
    fn the_page_starts_with_the_featured_picture() {
        let page = page_from(&json!({
            "id": "abc", "slug": "bonito", "title": "Bonito", "project_type": "shader", "downloads": 7,
            "gallery": [
                {"url": "a", "raw_url": "A", "featured": false, "ordering": 0},
                {"url": "b", "raw_url": null, "featured": true, "ordering": 3},
                {"raw_url": "sin miniatura"}
            ]
        }))
        .unwrap();
        assert_eq!(page.url, "https://modrinth.com/shader/bonito");
        let images: Vec<_> = page.images.iter().map(|i| (i.small.as_str(), i.large.as_str())).collect();
        assert_eq!(images, [("b", "b"), ("a", "A")]);
        assert!(page_from(&json!({"error": "not_found"})).is_none());
    }

    #[test]
    fn only_what_is_required_is_added() {
        let version = json!({"dependencies": [
            {"project_id": "a", "dependency_type": "required"},
            {"project_id": "b", "dependency_type": "optional"},
            {"project_id": null, "dependency_type": "required"},
            {"project_id": "c", "dependency_type": "incompatible"}
        ]});
        assert_eq!(required_projects(&version), ["a"]);
    }

    #[test]
    fn what_only_exists_for_other_loaders_is_not_needed() {
        assert!(!for_fabric(&[json!({"loaders": ["forge"]}), json!({"loaders": ["neoforge"]})]));
        assert!(for_fabric(&[json!({"loaders": ["neoforge"]}), json!({"loaders": ["fabric"]})]));
    }
}
