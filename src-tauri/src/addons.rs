use crate::config::{game_dir, safe_join, LauncherData, DEFAULT_MC_VERSION};
use crate::net::{download, get_json, write_atomic, Hash};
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

/// Fabric only loads what ends in ".jar": with this after it, the mod stays in its place without being loaded.
const DISABLED: &str = ".disabled";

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
    active_shader_in(&fs::read_to_string(game_dir().join("config/iris.properties")).ok()?)
}

/// None too if the player has turned them off in the game: Iris keeps the name of the pack.
fn active_shader_in(properties: &str) -> Option<String> {
    let value = |key: &str| properties.lines().find_map(|l| l.strip_prefix(key)).map(str::trim);
    if value("enableShaders=") == Some("false") {
        return None;
    }
    value("shaderPack=").filter(|pack| !pack.is_empty() && *pack != "(off)").map(Into::into)
}

pub fn set_active_shader(filename: Option<&str>) -> Result<(), String> {
    let cfg_dir = game_dir().join("config");
    fs::create_dir_all(&cfg_dir).map_err(|e| e.to_string())?;
    let props_path = cfg_dir.join("iris.properties");

    // Before the first time, those of CalvosCraft: the game only copies them if there are none
    let defaults = game_dir().join("configureddefaults/config/iris.properties");
    let mut lines: Vec<String> = match fs::read_to_string(&props_path).or_else(|_| fs::read_to_string(defaults)) {
        Ok(raw) => raw.lines().map(Into::into).collect(),
        Err(_) => vec!["# Iris Shaders config managed by CalvosCraft Launcher".to_string()],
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

fn options_file() -> PathBuf {
    game_dir().join("options.txt")
}

/// A line of the options of the game that is a list, such as `resourcePacks:["vanilla","file/a.zip"]`.
fn option_list(options: &str, key: &str) -> Vec<String> {
    let line = options.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(':'));
    line.and_then(|v| serde_json::from_str(v).ok()).unwrap_or_default()
}

fn with_option_list(options: &str, key: &str, list: &[String]) -> String {
    let line = format!("{key}:{}", serde_json::json!(list));
    let mut lines: Vec<&str> = options.lines().collect();
    match lines.iter().position(|l| l.strip_prefix(key).is_some_and(|rest| rest.starts_with(':'))) {
        Some(i) => lines[i] = &line,
        None => lines.push(&line),
    }
    lines.join("\n") + "\n"
}

/// The last pack of the list is the one that is seen over the others. One made for another version is only accepted by
/// the game if it is also in the second list, and the game itself takes it out of there if it was not necessary.
fn with_texture(options: &str, filename: &str, active: bool) -> String {
    let id = format!("file/{filename}");
    ["resourcePacks", "incompatibleResourcePacks"].into_iter().fold(options.to_string(), |options, key| {
        let mut list = option_list(&options, key);
        list.retain(|p| *p != id);
        if active {
            list.push(id.clone());
        }
        with_option_list(&options, key, &list)
    })
}

fn active_textures() -> Vec<String> {
    let options = fs::read_to_string(options_file()).unwrap_or_default();
    let list = option_list(&options, "resourcePacks").into_iter();
    list.filter_map(|p| p.strip_prefix("file/").map(Into::into)).collect()
}

fn set_texture_active(filename: &str, active: bool) -> Result<(), String> {
    let options = fs::read_to_string(options_file())
        .map_err(|_| "Abre el juego una vez para poder activar las texturas.".to_string())?;
    write_atomic(&options_file(), with_texture(&options, filename, active).as_bytes(), false)
        .map_err(|e| format!("No se ha podido guardar el cambio: {e}"))
}

fn set_mod_active(dir: &Path, filename: &str, active: bool) -> Result<(), String> {
    let name = filename.strip_suffix(DISABLED).unwrap_or(filename);
    let wanted = if active { name.to_string() } else { format!("{name}{DISABLED}") };
    if wanted == filename {
        return Ok(());
    }
    fs::rename(dir.join(filename), dir.join(wanted)).map_err(|e| format!("No se ha podido cambiar el mod: {e}"))
}

fn check_filename(filename: &str) -> Result<(), String> {
    if filename.contains('/') || filename.contains('\\') || filename.contains("..") {
        return Err("El nombre del archivo no es válido.".into());
    }
    Ok(())
}

fn is_managed(filename: &str, state: &LauncherData) -> bool {
    let mut names = state.managed_modpack_files.iter().filter_map(|p| Path::new(p).file_name()?.to_str());
    names.any(|n| n == filename)
}

/// Only one shader at a time, but as many textures and mods as the player wants.
pub fn set_addon_active(kind: &str, filename: &str, active: bool, state: &LauncherData) -> Result<(), String> {
    check_filename(filename)?;
    let dir = dir_for_kind(kind)?;
    if !dir.join(filename).is_file() {
        return Err("El archivo ya no está en la carpeta del juego.".into());
    }
    match kind {
        "shader" => set_active_shader(active.then_some(filename)),
        "resourcepack" => set_texture_active(filename, active),
        _ if is_managed(filename, state) => Err("Este mod forma parte de CalvosCraft y no se puede desactivar.".into()),
        _ => set_mod_active(&dir, filename, active),
    }
}

pub fn list_installed_addons(kind: &str, state: &LauncherData) -> Result<Vec<InstalledAddon>, String> {
    let dir = dir_for_kind(kind)?;
    let active_shader = if kind == "shader" {
        get_active_shader()
    } else {
        None
    };
    let textures = if kind == "resourcepack" { active_textures() } else { Vec::new() };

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
        if filename.ends_with(".txt") || filename.ends_with(".part") || filename.starts_with('.') {
            continue;
        }
        let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
        let active = match kind {
            "shader" => active_shader.as_deref() == Some(&filename),
            "mod" => filename.ends_with(".jar"),
            _ => textures.contains(&filename),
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

    let wanted = if kind == "mod" { ".jar" } else { ".zip" };
    if !filename.to_lowercase().ends_with(wanted) {
        return Err(format!("El archivo debe terminar en {wanted}."));
    }

    let dest = dir_for_kind(kind)?.join(&filename);
    // Chosen from the folder of the game itself: copying a file over itself would leave it empty
    let already_there = dest.canonicalize().is_ok_and(|d| src.canonicalize().is_ok_and(|s| s == d));
    if !already_there {
        fs::copy(src, &dest).map_err(|e| format!("No se ha podido copiar el archivo: {e}"))?;
    }
    let size_bytes = fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    let active = activate_new(kind, &filename);

    Ok(InstalledAddon {
        filename,
        path: dest.to_string_lossy().to_string(),
        size_bytes,
        active,
        managed_by_modpack: false,
    })
}

/// What has just been added is what the player wants to see. `false` if the game has not created its options yet.
fn activate_new(kind: &str, filename: &str) -> bool {
    match kind {
        "shader" => set_active_shader(Some(filename)).is_ok(),
        "resourcepack" => set_texture_active(filename, true).is_ok(),
        _ => {
            // The same mod could be here, disabled
            let _ = dir_for_kind(kind).and_then(|d| fs::remove_file(d.join(format!("{filename}{DISABLED}"))).map_err(|e| e.to_string()));
            true
        }
    }
}

pub fn delete_addon(kind: &str, filename: &str, state: &LauncherData) -> Result<(), String> {
    check_filename(filename)?;
    if kind == "mod" && is_managed(filename, state) {
        return Err("Este mod forma parte de CalvosCraft y no se puede eliminar.".into());
    }

    let path = dir_for_kind(kind)?.join(filename);
    if path.is_file() {
        fs::remove_file(&path).map_err(|e| format!("No se ha podido eliminar el archivo: {e}"))?;
    }
    if kind == "shader" && get_active_shader().as_deref() == Some(filename) {
        let _ = set_active_shader(None);
    }
    if kind == "resourcepack" && active_textures().iter().any(|t| t == filename) {
        let _ = set_texture_active(filename, false);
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

/// Reads whole files: never from the thread that draws the window.
fn hashes_of(dir: &Path) -> Vec<(String, String)> {
    let files = fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.path());
    files
        .filter_map(|path| {
            let name = path.file_name()?.to_str()?.to_string();
            let known = [".jar", ".zip", ".jar.disabled"].iter().any(|e| name.ends_with(e));
            let bytes = fs::read(&path).ok().filter(|_| known)?;
            Some((hex::encode(Sha512::digest(bytes)), name))
        })
        .collect()
}

/// The project of each installed file. Modrinth recognises them by their hash, so it also knows the ones of the modpack.
pub async fn installed_projects(client: &Client, kind: &str) -> Result<HashMap<String, String>, String> {
    let dir = dir_for_kind(kind)?;
    let files = tokio::task::spawn_blocking(move || hashes_of(&dir)).await.map_err(|e| e.to_string())?;
    if files.is_empty() {
        return Ok(HashMap::new());
    }
    let hashes: Vec<&str> = files.iter().map(|(hash, _)| hash.as_str()).collect();
    let fail = |e: reqwest::Error| format!("No se han podido consultar los extras instalados: {e}");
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
    Ok(files.into_iter().filter_map(|(hash, name)| Some((known.get(&hash)?["project_id"].as_str()?.to_string(), name))).collect())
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
    let mut here = HashMap::new();
    if kind == "mod" {
        here = installed_projects(client, kind).await?;
        if here.contains_key(project_id) {
            return Err("Este mod ya está instalado.".into());
        }
    }
    let mut known = HashSet::new();
    let mut disabled = Vec::new(); // Needed, and already here without being loaded

    // First everything is chosen, so that a mod is never left without what it needs
    known.insert(project_id.to_string());
    let mut pending = VecDeque::from([project_id.to_string()]);
    let mut files: Vec<AddonFile> = Vec::new();
    while let Some(project) = pending.pop_front() {
        if let Some(filename) = here.get(&project) {
            if filename.ends_with(DISABLED) {
                disabled.push(filename);
            }
            continue;
        }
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

    let mut installed: Vec<InstalledAddon> = Vec::new();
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
    for filename in disabled {
        set_mod_active(&dir, filename, true)?;
    }
    installed[0].active = activate_new(kind, &installed[0].filename);
    Ok(installed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shaders_turned_off_in_the_game_are_not_active() {
        let bsl = Some("BSL_v10.1.10.zip".to_string());
        assert_eq!(active_shader_in("#Iris\nenableShaders=true\nshaderPack=BSL_v10.1.10.zip\n"), bsl);
        assert_eq!(active_shader_in("shaderPack=BSL_v10.1.10.zip\n"), bsl);
        assert_eq!(active_shader_in("enableShaders=false\nshaderPack=BSL_v10.1.10.zip\n"), None);
        assert_eq!(active_shader_in("enableShaders=true\nshaderPack=(off)\n"), None);
        assert_eq!(active_shader_in("enableShaders=true\nshaderPack=\n"), None);
    }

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
    fn a_texture_goes_over_the_others_and_the_rest_of_the_options_stay() {
        let before = "lang:es_es\nresourcePacks:[\"vanilla\",\"file/a b.zip\"]\nrenderDistance:12\n";
        let on = with_texture(before, "nueva.zip", true);
        assert_eq!(option_list(&on, "resourcePacks"), ["vanilla", "file/a b.zip", "file/nueva.zip"]);
        assert_eq!(option_list(&on, "incompatibleResourcePacks"), ["file/nueva.zip"]);
        assert!(on.starts_with("lang:es_es\n") && on.contains("\nrenderDistance:12\n"));
        assert_eq!(with_texture(&on, "nueva.zip", true), on);
        let off = with_texture(&on, "nueva.zip", false);
        assert_eq!(off, format!("{before}incompatibleResourcePacks:[]\n"));
        assert_eq!(option_list("", "resourcePacks"), Vec::<String>::new());
    }

    #[test]
    fn a_disabled_mod_keeps_its_file() {
        let dir = std::env::temp_dir().join(format!("calvoscraft-{}", uuid::Uuid::new_v4()));
        write_atomic(&dir.join("a.jar"), b"x", false).unwrap();
        set_mod_active(&dir, "a.jar", false).unwrap();
        assert!(!dir.join("a.jar").exists());
        assert_eq!(hashes_of(&dir)[0].1, "a.jar.disabled");
        set_mod_active(&dir, "a.jar.disabled", true).unwrap();
        set_mod_active(&dir, "a.jar", true).unwrap();
        assert_eq!(fs::read(dir.join("a.jar")).unwrap(), b"x");
        fs::remove_dir_all(dir).unwrap();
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
