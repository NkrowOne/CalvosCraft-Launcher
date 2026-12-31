use crate::quality::Level;
use crate::net::{with_suffix, write_atomic};
use crate::vault;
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
#[serde(default)]
pub struct SkinInfo {
    /// "custom" (MineSkin/URL), "mojang" (nick), "none" (the player has taken it off) or "default" (never chosen)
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

/// What the player asked for in the form. The server creates an account only if it was `Register`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AccountAction {
    Login,
    Register,
}

/// Why the server did not let the player in the last time.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AccountIssue {
    WrongPassword,
    NoAccount,
    NameTaken,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub kind: AccountKind,
    /// Password for CalvosCraft (non-Microsoft) auto-login without /login
    #[serde(default, rename = "password_enc", with = "vault::password")]
    pub password: Option<String>,
    /// `None` in accounts saved up to version 1.3.0: the server logs in or registers, whichever is needed
    #[serde(default)]
    pub action: Option<AccountAction>,
    #[serde(default)]
    pub issue: Option<AccountIssue>,
    /// Microsoft Minecraft access token
    #[serde(default, with = "vault::token")]
    pub access_token: Option<String>,
    /// Microsoft OAuth refresh token
    #[serde(default, with = "vault::token")]
    pub refresh_token: Option<String>,
    /// Token expiration unix timestamp (seconds)
    #[serde(default)]
    pub expires_at: Option<i64>,
    #[serde(default)]
    pub skin: SkinInfo,
}

impl Account {
    /// Takes the new Microsoft session. The skin chosen in the launcher stays.
    pub fn renew(&mut self, fresh: Account) {
        self.username = fresh.username;
        self.access_token = fresh.access_token;
        self.refresh_token = fresh.refresh_token;
        self.expires_at = fresh.expires_at;
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicAccount {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub kind: AccountKind,
    pub has_password: bool,
    pub issue: Option<AccountIssue>,
    pub skin: SkinInfo,
}

impl From<&Account> for PublicAccount {
    fn from(a: &Account) -> Self {
        Self {
            id: a.id.clone(),
            username: a.username.clone(),
            uuid: a.uuid.clone(),
            kind: a.kind.clone(),
            has_password: a.password.as_ref().is_some_and(|p| !p.is_empty()),
            issue: a.issue,
            skin: a.skin.clone(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct LauncherSettings {
    pub ram_mb: u32,
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub auto_connect: bool,
    /// The launcher always closes with the game open. This is about when the game ends.
    pub reopen_after_game: bool,
    pub java_path_override: Option<String>,
    pub jvm_args: String,
    pub music_enabled: bool,
    pub music_volume: u8,
    pub animated_background: bool,
}

/// What Java is told about the memory of the game. Nearly everything the game keeps lives for a long time: it goes to its
/// final place at the second cleaning, and not at the fifteenth, and each cleaning is smaller. Pauses longer than a frame
/// go down to almost half. SweeperThreshold and MetaspaceSize avoid a long cleaning that Java started on its own just after
/// entering the city, because of the code it had compiled. The last one is for a future Java that lacks any of these.
const JVM_ARGS: &str = "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=40 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=15 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20 -XX:MaxTenuringThreshold=2 -XX:-G1UseAdaptiveIHOP -XX:InitiatingHeapOccupancyPercent=55 -XX:ReservedCodeCacheSize=400M -XX:SweeperThreshold=50 -XX:MetaspaceSize=512M -XX:+PerfDisableSharedMem -XX:+IgnoreUnrecognizedVMOptions";
/// The ones up to version 1.6.0, which are saved in every computer.
const OLD_JVM_ARGS: &str = "-XX:+UseG1GC -XX:+ParallelRefProcEnabled -XX:MaxGCPauseMillis=200 -XX:+UnlockExperimentalVMOptions -XX:+DisableExplicitGC -XX:G1NewSizePercent=30 -XX:G1MaxNewSizePercent=40 -XX:G1HeapRegionSize=8M -XX:G1ReservePercent=20";

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            ram_mb: 4096,
            width: 1280,
            height: 720,
            fullscreen: false,
            auto_connect: true,
            reopen_after_game: true,
            java_path_override: None,
            jvm_args: JVM_ARGS.to_string(),
            music_enabled: true,
            music_volume: 30,
            animated_background: true,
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
#[serde(default)]
pub struct LauncherData {
    pub accounts: Vec<Account>,
    pub active_account_id: Option<String>,
    pub settings: LauncherSettings,
    pub installed_modpack_version: Option<String>,
    pub installed_modpack_sha512: Option<String>,
    /// To play what is installed when the web does not answer
    pub installed_minecraft: Option<String>,
    pub installed_fabric: Option<String>,
    pub managed_modpack_files: Vec<String>,
    pub skin_library: Vec<SavedSkin>,
    /// Names of players. Only on this computer: nobody else knows about the list
    pub friends: Vec<String>,
    /// The last graphics level chosen here. The options themselves are in the game
    pub quality: Option<Level>,
    /// It was not chosen by the player, but by the launcher, because the computer is a modest one
    pub quality_by_launcher: bool,
    /// The player has read the advice about it, or has chosen a level
    pub quality_advice_read: bool,
    /// The music was already turned down from the 80 of version 1.0.0
    pub music_turned_down: bool,
}

impl LauncherData {
    /// Nobody can edit them in the launcher: if they are the old ones, nobody chose them.
    fn renew_jvm_args(mut self) -> Self {
        if self.settings.jvm_args == OLD_JVM_ARGS {
            self.settings.jvm_args = JVM_ARGS.to_string();
        }
        self
    }

    /// Version 1.0.0 saved its 80 even if nobody had chosen it. Only once: whoever wants 80 can set it again.
    fn turn_music_down(mut self) -> Self {
        if !self.music_turned_down && self.settings.music_volume == 80 {
            self.settings.music_volume = LauncherSettings::default().music_volume;
        }
        self.music_turned_down = true;
        self
    }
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
    if cfg!(test) {
        return std::env::temp_dir().join(format!("calvoscraft-pruebas-{}", std::process::id()));
    }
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

/// If the file is damaged it is put aside, never overwritten, and the copy is used.
fn load_state_from(path: &Path) -> LauncherData {
    for candidate in [path, &with_suffix(path, "bak")] {
        let Ok(raw) = fs::read_to_string(candidate) else {
            continue;
        };
        match serde_json::from_str::<LauncherData>(&raw) {
            Ok(data) => return data.turn_music_down().renew_jvm_args(),
            Err(_) => {
                let _ = fs::rename(candidate, with_suffix(candidate, "danado"));
            }
        }
    }
    LauncherData::default().turn_music_down()
}

fn save_state_to(path: &Path, state: &LauncherData) -> Result<(), String> {
    let json = serde_json::to_string_pretty(state).map_err(|e| format!("No se han podido guardar los datos: {e}"))?;
    for target in [path, &with_suffix(path, "bak")] {
        write_atomic(target, json.as_bytes(), true).map_err(|e| format!("No se han podido guardar los datos: {e}"))?;
    }
    Ok(())
}

pub fn total_memory_mb() -> u64 {
    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    sys.total_memory() / (1024 * 1024)
}

/// A computer sold with 16 GB says it has 15 or less, because the graphics card and Windows keep a part.
pub fn recommended_memory(total_mb: u64) -> u32 {
    match total_mb {
        14_000.. => 6144,
        7_000.. => 4096,
        _ => 3072,
    }
}

pub fn load_state() -> LauncherData {
    let path = state_file();
    let first_time = !path.exists() && !with_suffix(&path, "bak").exists();
    let mut data = load_state_from(&path);
    if first_time {
        data.settings.ram_mb = recommended_memory(total_memory_mb());
    }
    if path.exists() {
        let _ = save_state_to(&path, &data); // Version 1.0.0 left the Microsoft tokens in clear
    }
    data
}

pub fn save_state(state: &LauncherData) -> Result<(), String> {
    save_state_to(&state_file(), state)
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

    fn file() -> PathBuf {
        std::env::temp_dir().join(format!("calvoscraft-{}", uuid::Uuid::new_v4())).join("launcher-state.json")
    }

    /// As version 1.0.0 wrote it: hidden password, tokens in clear and a setting that no longer exists.
    const FROM_1_0_0: &str = r#"{
        "accounts": [
            {"id": "a", "username": "CalvoLanza", "uuid": "u", "kind": "calvoscraft", "password_enc": "IA0NR11Adw==",
             "access_token": null, "refresh_token": null, "expires_at": null,
             "skin": {"source": "default", "url": null, "mojang_nick": null, "local_file": null, "variant": "slim"}},
            {"id": "b", "username": "ConMicrosoft", "uuid": "v", "kind": "microsoft", "password_enc": null,
             "access_token": "acceso", "refresh_token": "renovar", "expires_at": 5,
             "skin": {"source": "default", "url": null, "mojang_nick": null, "local_file": null, "variant": "classic"}}
        ],
        "active_account_id": "b",
        "settings": {"ram_mb": 5120, "width": 1280, "height": 720, "fullscreen": false, "auto_connect": true,
                     "close_on_launch": false, "java_path_override": null, "jvm_args": "", "microsoft_client_id": "x", "update_channel": "beta"},
        "installed_modpack_version": "1.0.0", "installed_modpack_sha512": "abc", "managed_modpack_files": ["mods/a.jar"]
    }"#;

    #[test]
    fn state_saved_by_v1_0_0_still_loads_and_gets_sealed() {
        let path = file();
        write_atomic(&path, FROM_1_0_0.as_bytes(), false).unwrap();
        for _ in 0..2 {
            let data = load_state_from(&path);
            assert_eq!(data.accounts[0].password.as_deref(), Some("cla1234"));
            assert_eq!(data.accounts[1].refresh_token.as_deref(), Some("renovar"));
            assert_eq!((data.settings.ram_mb, data.settings.music_volume), (5120, 30));
            save_state_to(&path, &data).unwrap();
            let raw = fs::read_to_string(&path).unwrap();
            assert!(!raw.contains("cla1234") && !raw.contains("renovar") && !raw.contains("\"acceso\""));
        }
    }

    #[test]
    fn the_music_is_only_turned_down_if_nobody_chose_the_volume() {
        let path = file();
        for (saved, loaded) in [(80, 30), (55, 55), (100, 100)] {
            let old = format!(r#"{{"settings": {{"music_volume": {saved}}}}}"#);
            write_atomic(&path, old.as_bytes(), false).unwrap();
            let mut data = load_state_from(&path);
            assert_eq!(data.settings.music_volume, loaded);
            data.settings.music_volume = 80;
            save_state_to(&path, &data).unwrap();
            assert_eq!(load_state_from(&path).settings.music_volume, 80);
        }
    }

    #[test]
    fn the_old_java_options_are_renewed_and_your_own_are_not() {
        let path = file();
        for (saved, loaded) in [(OLD_JVM_ARGS, JVM_ARGS), ("", ""), ("-XX:+UseZGC", "-XX:+UseZGC")] {
            write_atomic(&path, format!(r#"{{"settings": {{"jvm_args": "{saved}"}}}}"#).as_bytes(), false).unwrap();
            assert_eq!(load_state_from(&path).settings.jvm_args, loaded);
        }
    }

    #[test]
    fn the_memory_follows_what_the_computer_was_sold_with() {
        for (total, wanted) in [(3_900, 3072), (7_600, 4096), (8_192, 4096), (15_300, 6144), (15_990, 6144), (32_600, 6144)] {
            assert_eq!(recommended_memory(total), wanted);
        }
    }

    #[test]
    fn a_damaged_file_does_not_lose_the_accounts() {
        let path = file();
        let mut data: LauncherData = serde_json::from_str(FROM_1_0_0).unwrap();
        data.active_account_id = Some("a".into());
        save_state_to(&path, &data).unwrap();
        fs::write(&path, "{\"accounts\": [{").unwrap();
        assert_eq!(load_state_from(&path).accounts.len(), 2);
        assert!(with_suffix(&path, "danado").exists());
    }
}
