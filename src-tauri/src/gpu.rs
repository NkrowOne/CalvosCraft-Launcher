//! On a computer with two graphics cards, Windows decides which one each program uses, and for Java it often
//! picks the weak one. The launcher asks for the powerful one for the Java of the game, in the same list as
//! Settings > Display > Graphics. It is per user and needs no permissions.
//!
//! What the player has already chosen there is never changed.

use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE,
    KEY_SET_VALUE, REG_SZ,
};

const LIST: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const HIGH_PERFORMANCE: &str = "GpuPreference=2;";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// As Windows writes it in that list: whole, with `\` and without the prefix of long paths.
fn name_of(program: &Path) -> Option<String> {
    let path = std::path::absolute(program).ok()?.to_string_lossy().replace('/', "\\");
    Some(path.strip_prefix(r"\\?\").unwrap_or(&path).to_string())
}

/// `true` if it has been written now. With any choice already there, nothing is touched.
fn ask_in(list: &str, program: &Path) -> bool {
    let Some(name) = name_of(program).map(|n| wide(&n)) else {
        return false;
    };
    let mut key: HKEY = null_mut();
    let access = KEY_QUERY_VALUE | KEY_SET_VALUE;
    let opened =
        unsafe { RegCreateKeyExW(HKEY_CURRENT_USER, wide(list).as_ptr(), 0, null(), 0, access, null(), &mut key, null_mut()) };
    if opened != ERROR_SUCCESS {
        return false;
    }
    let found = unsafe { RegQueryValueExW(key, name.as_ptr(), null(), null_mut(), null_mut(), null_mut()) };
    let mut written = false;
    if found == ERROR_FILE_NOT_FOUND {
        let value = wide(HIGH_PERFORMANCE);
        let size = (value.len() * 2) as u32;
        written = unsafe { RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, value.as_ptr().cast(), size) } == ERROR_SUCCESS;
    }
    unsafe { RegCloseKey(key) };
    written
}

/// Before starting the game. If it cannot be done, the game opens as always.
pub fn ask_for_the_powerful_card(java: &Path) {
    ask_in(LIST, java);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn read(list: &str, name: &str) -> String {
        let out = Command::new("reg").args(["query", &format!(r"HKCU\{list}"), "/v", name]).output().unwrap();
        String::from_utf8_lossy(&out.stdout).to_string()
    }

    #[test]
    fn it_asks_once_and_respects_what_the_player_chose() {
        let list = format!(r"Software\CalvosCraft-prueba-{}", uuid::Uuid::new_v4());
        let java = Path::new(r"C:\Users\José D'Artagnan\runtime/java-25/bin/javaw.exe");
        let name = r"C:\Users\José D'Artagnan\runtime\java-25\bin\javaw.exe";
        assert!(ask_in(&list, java));
        assert!(read(&list, name).contains("GpuPreference=2;"));
        assert!(!ask_in(&list, java));
        // The player chooses the saving one in Windows
        let chosen = Command::new("reg")
            .args(["add", &format!(r"HKCU\{list}"), "/v", name, "/t", "REG_SZ", "/d", "GpuPreference=1;", "/f"])
            .output()
            .unwrap();
        assert!(chosen.status.success());
        assert!(!ask_in(&list, java));
        assert!(read(&list, name).contains("GpuPreference=1;"));
        let _ = Command::new("reg").args(["delete", &format!(r"HKCU\{list}"), "/f"]).output();
    }
}
