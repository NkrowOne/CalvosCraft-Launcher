//! Detects and removes the lines of the system `hosts` file that divert the servers needed to
//! sign in and play. Other launchers leave them behind, and the game only says that the session is not valid.

use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

/// Nobody has a good reason to divert these. Only the ones that signing in, playing or downloading the game
/// need: blocking telemetry or advertising of the same companies is the player's choice and breaks nothing.
const OFFICIAL_HOSTS: &[&str] = &[
    "login.live.com",
    "login.microsoftonline.com",
    "user.auth.xboxlive.com",
    "xsts.auth.xboxlive.com",
    "api.minecraftservices.com",
    "sessionserver.mojang.com",
    "authserver.mojang.com",
    "api.mojang.com",
    "piston-meta.mojang.com",
    "piston-data.mojang.com",
    "launchermeta.mojang.com",
    "launcher.mojang.com",
    "libraries.minecraft.net",
    "resources.download.minecraft.net",
    "textures.minecraft.net",
];

const OWN_DOMAIN: &str = "calvos.gg";

#[cfg(windows)]
const REPAIR_FLAG: &str = "--limpiar-hosts";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HostsIssue {
    pub path: String,
    pub domains: Vec<String>,
}

/// Asked to Windows, because the program that writes has administrator rights and
/// a variable of the player's session must not decide where.
#[cfg(windows)]
fn system_dir() -> PathBuf {
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buf = [0u16; 260];
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if len == 0 || len >= buf.len() {
        return PathBuf::from(r"C:\Windows\System32");
    }
    PathBuf::from(String::from_utf16_lossy(&buf[..len]))
}

pub fn hosts_path() -> PathBuf {
    #[cfg(windows)]
    {
        system_dir().join(r"drivers\etc\hosts")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/etc/hosts")
    }
}

fn is_own(host: &str) -> bool {
    host == OWN_DOMAIN || host.strip_suffix(OWN_DOMAIN).is_some_and(|h| h.ends_with('.'))
}

/// `host` in lower case and without the final dot. Our server may be diverted on purpose to the address
/// it has in a home network, so there only an address that leads nowhere counts.
fn is_diverted(address: &str, host: &str) -> bool {
    OFFICIAL_HOSTS.contains(&host)
        || (is_own(host) && address.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback() || ip.is_unspecified()))
}

/// Removes only the names that are diverted. The rest is kept byte by byte: Windows saves this file in the
/// encoding of each country, so it is not always UTF-8.
pub fn clean_content(content: &[u8]) -> (Vec<u8>, Vec<String>) {
    let mut diverted = BTreeSet::new();
    let mut out = Vec::with_capacity(content.len());
    for line in content.split_inclusive(|b| *b == b'\n') {
        let end = line.iter().position(|b| matches!(b, b'#' | b'\r' | b'\n')).unwrap_or(line.len());
        let (code, rest) = line.split_at(end);
        let mut words = code.split(u8::is_ascii_whitespace).filter(|w| !w.is_empty());
        let address = words.next().unwrap_or_default();
        let (bad, good): (Vec<&[u8]>, Vec<&[u8]>) = words.partition(|w| {
            let host = String::from_utf8_lossy(w).trim_end_matches('.').to_ascii_lowercase();
            let bad = is_diverted(&String::from_utf8_lossy(address), &host);
            if bad {
                diverted.insert(host);
            }
            bad
        });
        if bad.is_empty() {
            out.extend_from_slice(line);
        } else if !good.is_empty() {
            out.extend_from_slice(address);
            for host in good {
                out.push(b' ');
                out.extend_from_slice(host);
            }
            if rest.starts_with(b"#") {
                out.push(b' ');
            }
            out.extend_from_slice(rest);
        }
    }
    (out, diverted.into_iter().collect())
}

pub fn check_path(path: &Path) -> Option<HostsIssue> {
    let (_, domains) = clean_content(&fs::read(path).ok()?);
    (!domains.is_empty()).then(|| HostsIssue { path: path.to_string_lossy().into_owned(), domains })
}

pub fn check() -> Option<HostsIssue> {
    check_path(&hosts_path())
}

/// Diverting our server affects every account; the official ones, only those of Microsoft.
pub fn blocking_for(microsoft: bool) -> Option<HostsIssue> {
    check().filter(|issue| microsoft || issue.domains.iter().any(|d| is_own(d)))
}

pub fn block_message(issue: &HostsIssue) -> String {
    format!(
        "El archivo hosts de tu sistema impide iniciar sesión. Pulsa «Corregir archivo hosts» para solucionarlo: {}",
        issue.domains.join(", ")
    )
}

fn backup_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".calvoscraft.bak");
    PathBuf::from(name)
}

/// Written in place, and not with a new file, so that the permissions of the original stay.
fn clean_file(path: &Path) -> std::io::Result<()> {
    let content = fs::read(path)?;
    let (cleaned, domains) = clean_content(&content);
    if domains.is_empty() {
        return Ok(());
    }
    fs::write(backup_of(path), &content)?;
    #[cfg(windows)]
    {
        let mut permissions = fs::metadata(path)?.permissions();
        if permissions.readonly() {
            #[allow(clippy::permissions_set_readonly_false)] // Only the attribute of Windows
            permissions.set_readonly(false);
            fs::set_permissions(path, permissions)?;
        }
    }
    if let Err(e) = fs::write(path, cleaned) {
        let _ = fs::write(path, &content);
        return Err(e);
    }
    flush_dns();
    Ok(())
}

/// Asks for administrator rights if they are needed.
pub fn repair() -> Result<Option<HostsIssue>, String> {
    let path = hosts_path();
    if let Err(e) = clean_file(&path) {
        if e.kind() != ErrorKind::PermissionDenied {
            return Err(format!("No se ha podido corregir el archivo hosts: {e}"));
        }
        elevated_clean(&path)?;
    }
    match check_path(&path) {
        None => Ok(None),
        Some(_) => Err("El archivo hosts no ha cambiado. Comprueba si tu antivirus lo protege y vuelve a intentarlo.".into()),
    }
}

fn flush_dns() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new(system_dir().join("ipconfig.exe"))
            .arg("/flushdns")
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
}

/// The launcher itself, opened with administrator rights only for this. Returns whether it was that case.
pub fn repair_if_asked() -> bool {
    #[cfg(windows)]
    if std::env::args().any(|a| a == REPAIR_FLAG) {
        std::process::exit(clean_file(&hosts_path()).is_err().into());
    }
    false
}

/// The launcher opens itself, so Windows shows its name when asking for permission, and the program with
/// rights reads and cleans the file on its own: it takes nothing that another program could have changed.
#[cfg(windows)]
fn elevated_clean(_path: &Path) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_CANCELLED};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};

    const MAX_WAIT_MS: u32 = 60_000;
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let program = std::env::current_exe().map_err(|e| format!("No se ha podido corregir el archivo hosts: {e}"))?;
    let (verb, file, args) = (wide("runas".as_ref()), wide(program.as_os_str()), wide(REPAIR_FLAG.as_ref()));

    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = args.as_ptr();
    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        return Err(match unsafe { GetLastError() } {
            ERROR_CANCELLED => PERMISSION_NEEDED.into(),
            code => format!("No se han podido solicitar los permisos de administrador: error {code}"),
        });
    }
    let mut code = 1;
    if !info.hProcess.is_null() {
        unsafe {
            WaitForSingleObject(info.hProcess, MAX_WAIT_MS);
            GetExitCodeProcess(info.hProcess, &mut code);
            CloseHandle(info.hProcess);
        }
    }
    if code == 0 {
        Ok(())
    } else {
        Err("Windows no ha permitido modificar el archivo hosts. Comprueba si tu antivirus lo protege y vuelve a intentarlo.".into())
    }
}

const PERMISSION_NEEDED: &str = "Se necesitan permisos de administrador para corregir el archivo hosts. Acepta el aviso del sistema.";

#[cfg(not(windows))]
fn elevated_clean(path: &Path) -> Result<(), String> {
    let content = fs::read(path).map_err(|e| format!("No se ha podido leer el archivo hosts: {e}"))?;
    let tmp = crate::config::data_dir().join("hosts.clean.tmp");
    crate::net::write_atomic(&tmp, &clean_content(&content).0, true)
        .map_err(|e| format!("No se ha podido corregir el archivo hosts: {e}"))?;
    let result = elevated_copy(&tmp, path);
    let _ = fs::remove_file(&tmp);
    match result {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err(PERMISSION_NEEDED.into()),
        Err(e) => Err(format!("No se han podido solicitar los permisos de administrador: {e}")),
    }
}

#[cfg(target_os = "macos")]
fn elevated_copy(src: &Path, target: &Path) -> std::io::Result<std::process::ExitStatus> {
    let quote = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', r"'\''"));
    let shell = format!(
        "cp {dst} {bak} && cat {src} > {dst} && dscacheutil -flushcache",
        src = quote(src),
        dst = quote(target),
        bak = quote(&backup_of(target)),
    );
    let script = format!(
        "do shell script \"{}\" with administrator privileges",
        shell.replace('\\', "\\\\").replace('"', "\\\"")
    );
    std::process::Command::new("osascript").args(["-e", &script]).status()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn elevated_copy(src: &Path, target: &Path) -> std::io::Result<std::process::ExitStatus> {
    std::process::Command::new("pkexec")
        .args(["sh", "-c", "cp \"$2\" \"$3\" && cat \"$1\" > \"$2\"", "--"])
        .args([src, target, &backup_of(target)])
        .status()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(input: &str) -> (String, Vec<String>) {
        let (out, domains) = clean_content(input.as_bytes());
        (String::from_utf8(out).unwrap(), domains)
    }

    #[test]
    fn removes_only_the_diverted_names() {
        let (cleaned, domains) = clean(
            "# Comentario\r\n127.0.0.1 localhost\r\n\
             51.195.12.34 SessionServer.mojang.com authserver.mojang.com # EasyMC\r\n\
             127.0.0.1\tmiweb.local api.minecraftservices.com. # mi web\r\n\
             0.0.0.0 minecraft.calvos.gg\r\n192.168.1.50 servidor-casa",
        );
        assert_eq!(
            domains,
            ["api.minecraftservices.com", "authserver.mojang.com", "minecraft.calvos.gg", "sessionserver.mojang.com"]
        );
        assert_eq!(
            cleaned,
            "# Comentario\r\n127.0.0.1 localhost\r\n127.0.0.1 miweb.local # mi web\r\n192.168.1.50 servidor-casa"
        );
    }

    #[test]
    fn what_does_not_prevent_playing_is_respected() {
        let input = "# 127.0.0.1 sessionserver.mojang.com\n\
                     0.0.0.0 snoop.minecraft.net telemetry.xboxlive.com notmojang.com\n\
                     192.168.1.20 minecraft.calvos.gg\n0.0.0.0 mycalvos.gg\n::1 localhost\n";
        assert_eq!(clean(input), (input.to_string(), vec![]));
    }

    #[test]
    fn the_file_is_cleaned_with_a_copy_and_its_encoding() {
        let path = std::env::temp_dir().join(format!("hosts-{}", uuid::Uuid::new_v4()));
        let original = b"# Direcci\xf3n de casa\r\n10.0.0.2 casa\r\n1.2.3.4 api.mojang.com\r\n";
        fs::write(&path, original).unwrap();
        assert_eq!(check_path(&path).unwrap().domains, ["api.mojang.com"]);
        clean_file(&path).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"# Direcci\xf3n de casa\r\n10.0.0.2 casa\r\n");
        assert_eq!(fs::read(backup_of(&path)).unwrap(), original);
        assert!(check_path(&path).is_none());
        fs::remove_file(backup_of(&path)).unwrap();
        fs::remove_file(path).unwrap();
    }
}
