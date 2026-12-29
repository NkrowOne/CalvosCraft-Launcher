use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const SERVER_HOST: &str = "minecraft.calvos.gg";
pub const SERVER_PORT: u16 = 25565;
pub const WEB_BASE_URL: &str = "https://minecraft.calvos.gg";
pub const DEFAULT_MC_VERSION: &str = "26.3";
pub const DEFAULT_FABRIC_VERSION: &str = "0.20.1";

/// Who the launcher says it is to Microsoft. Releases take it from the repository variable
/// MICROSOFT_CLIENT_ID; the fallback belongs to PollyMC and can stop working at any moment.
pub const MICROSOFT_CLIENT_ID: &str = match option_env!("MICROSOFT_CLIENT_ID") {
    Some(id) if !id.is_empty() => id,
    _ => "c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb",
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    Microsoft,
    CalvosCraft,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkinInfo {
    /// "custom" (MineSkin/URL), "mojang" (nick), or "default"
    pub source: String,
    /// Public texture URL (e.g. textures.minecraft.net or mineskin) for SkinRestorer & 3D viewer
    pub url: Option<String>,
    /// Mojang username if copied from another player
    pub mojang_nick: Option<String>,
    /// Local cached PNG path (base64 data URL returned to frontend when needed)
    pub local_file: Option<String>,
    /// "classic" (Steve) or "slim" (Alex)
    pub variant: String,
}

impl Default for SkinInfo {
    fn default() -> Self {
        Self {
            source: "default".to_string(),
            url: None,
            mojang_nick: None,
            local_file: None,
            variant: "classic".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub kind: AccountKind,
    /// Obfuscated password for CalvosCraft (non-Microsoft) auto-login without /login
    pub password_enc: Option<String>,
    /// Microsoft Minecraft access token
    pub access_token: Option<String>,
    /// Microsoft OAuth refresh token
    pub refresh_token: Option<String>,
    /// Token expiration unix timestamp (seconds)
    pub expires_at: Option<i64>,
    pub skin: SkinInfo,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicAccount {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub kind: AccountKind,
    pub has_password: bool,
    pub skin: SkinInfo,
}

impl From<&Account> for PublicAccount {
    fn from(a: &Account) -> Self {
        Self {
            id: a.id.clone(),
            username: a.username.clone(),
            uuid: a.uuid.clone(),
            kind: a.kind.clone(),
            has_password: a.password_enc.as_ref().map(|p| !p.is_empty()).unwrap_or(false),
            skin: a.skin.clone(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_music_volume() -> u8 {
    80
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LauncherSettings {
    pub ram_mb: u32,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub auto_connect: bool,
    pub close_on_launch: bool,
    pub java_path_override: Option<String>,
    pub jvm_args: String,
    #[serde(default = "default_true")]
    pub music_enabled: bool,
    #[serde(default = "default_music_volume")]
    pub music_volume: u8,
    #[serde(default = "default_true")]
    pub music_pause_on_game: bool,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            ram_mb: 4096,
            width: 1280,
            height: 720,
            fullscreen: false,
            auto_connect: true,
            close_on_launch: false,
            java_path_override: None,
            jvm_args: "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20".to_string(),
            music_enabled: true,
            music_volume: 80,
            music_pause_on_game: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSkin {
    pub id: String,
    pub name: String,
    pub skin: SkinInfo,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LauncherData {
    pub accounts: Vec<Account>,
    pub active_account_id: Option<String>,
    pub settings: LauncherSettings,
    pub installed_modpack_version: Option<String>,
    pub installed_modpack_sha512: Option<String>,
    pub managed_modpack_files: Vec<String>,
    #[serde(default)]
    pub skin_library: Vec<SavedSkin>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemInfoDto {
    pub total_ram_mb: u64,
    pub recommended_ram_mb: u32,
    pub os: String,
    pub arch: String,
    pub game_dir: String,
    pub launcher_version: String,
}

pub fn data_dir() -> PathBuf {
    if let Some(proj) = ProjectDirs::from("gg", "calvos", "CalvosCraftLauncher") {
        let dir = proj.data_local_dir().to_path_buf();
        let _ = fs::create_dir_all(&dir);
        return dir;
    }
    let fallback = PathBuf::from(".calvoscraft-launcher");
    let _ = fs::create_dir_all(&fallback);
    fallback
}

pub fn game_dir() -> PathBuf {
    let dir = data_dir().join("instance");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn runtime_dir() -> PathBuf {
    let dir = data_dir().join("runtime");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn skins_dir() -> PathBuf {
    let dir = data_dir().join("skins");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn state_file() -> PathBuf {
    data_dir().join("launcher-state.json")
}

pub fn load_state() -> LauncherData {
    let path = state_file();
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(parsed) = serde_json::from_str::<LauncherData>(&raw) {
            return parsed;
        }
    }
    LauncherData::default()
}

pub fn save_state(state: &LauncherData) -> Result<(), String> {
    let path = state_file();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("No se pudo crear carpeta de datos: {e}"))?;
    }
    let json = serde_json::to_string_pretty(state)
        .map_err(|e| format!("Error serializando estado: {e}"))?;
    fs::write(&path, json).map_err(|e| format!("Error guardando estado: {e}"))
}

pub fn safe_join(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let clean = relative.replace('\\', "/");
    if clean.starts_with('/') || clean.contains("..") {
        return Err(format!("Ruta no permitida: {relative}"));
    }
    Ok(root.join(clean))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Settings lose and gain fields: nobody may lose their accounts because of it.
    #[test]
    fn state_saved_by_v1_0_0_still_loads() {
        let mut old = serde_json::to_value(LauncherData::default()).unwrap();
        old["settings"]["microsoft_client_id"] = "c36a9fb6-4f2a-41ff-90bd-ae7cc92031eb".into();
        old["settings"]["ram_mb"] = 5120.into();
        let loaded: LauncherData = serde_json::from_value(old).unwrap();
        assert_eq!(loaded.settings.ram_mb, 5120);
    }
}
