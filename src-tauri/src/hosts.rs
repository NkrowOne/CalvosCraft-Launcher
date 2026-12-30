//! Detects and cleans entries in the system `hosts` file that hijack Mojang,
//! Microsoft/Xbox or CalvosCraft domains (typically left behind by third-party
//! or cracked launchers) and cause immediate login disconnects.

use serde::Serialize;
use std::collections::BTreeSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Domains whose redirection in `hosts` breaks official login, skins or CalvosCraft.
const PROTECTED_DOMAINS: &[&str] = &[
    "mojang.com",
    "minecraftservices.com",
    "minecraft.net",
    "xboxlive.com",
    "calvos.gg",
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HostsIssue {
    pub path: String,
    pub domains: Vec<String>,
}

pub fn hosts_path() -> PathBuf {
    #[cfg(windows)]
    {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        PathBuf::from(root).join(r"System32\drivers\etc\hosts")
    }
    #[cfg(not(windows))]
    {
        PathBuf::from("/etc/hosts")
    }
}

fn is_domain_match(host: &str, domain: &str) -> bool {
    let h = host.trim_end_matches('.');
    h.eq_ignore_ascii_case(domain)
        || (h.len() > domain.len()
            && h.as_bytes()[h.len() - domain.len() - 1] == b'.'
            && h[h.len() - domain.len()..].eq_ignore_ascii_case(domain))
}

fn is_protected_host(host: &str) -> bool {
    PROTECTED_DOMAINS.iter().any(|d| is_domain_match(host, d))
}

/// Removes only protected Minecraft/Microsoft/CalvosCraft hostnames from `hosts` content,
/// keeping comments, line endings and all unrelated host entries intact.
pub fn clean_content(content: &str) -> (String, Vec<String>) {
    let eol = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let had_trailing_newline = content.ends_with('\n');
    let mut blocked = BTreeSet::new();
    let mut kept_lines: Vec<String> = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        let (code, comment) = match line.find('#') {
            Some(i) => (&line[..i], Some(&line[i..])),
            None => (line, None),
        };
        let mut tokens = code.split_ascii_whitespace();
        let Some(ip) = tokens.next() else {
            kept_lines.push(line.to_string());
            continue;
        };
        let hosts: Vec<&str> = tokens.collect();
        if hosts.is_empty() {
            kept_lines.push(line.to_string());
            continue;
        }

        let mut remaining: Vec<&str> = Vec::new();
        let mut line_had_blocked = false;
        for h in hosts {
            if is_protected_host(h) {
                blocked.insert(h.trim_end_matches('.').to_ascii_lowercase());
                line_had_blocked = true;
            } else {
                remaining.push(h);
            }
        }

        if !line_had_blocked {
            kept_lines.push(line.to_string());
        } else if !remaining.is_empty() {
            let mut rebuilt = format!("{ip} {}", remaining.join(" "));
            if let Some(c) = comment {
                rebuilt.push(' ');
                rebuilt.push_str(c);
            }
            kept_lines.push(rebuilt);
        }
        // If all hosts on the line were protected, drop the whole line.
    }

    let mut out = kept_lines.join(eol);
    if had_trailing_newline && !out.is_empty() {
        out.push_str(eol);
    }
    (out, blocked.into_iter().collect())
}

pub fn check_path(path: &Path) -> Option<HostsIssue> {
    let raw = fs::read(path).ok()?;
    let content = String::from_utf8_lossy(&raw);
    let (_, domains) = clean_content(&content);
    if domains.is_empty() {
        None
    } else {
        Some(HostsIssue {
            path: path.to_string_lossy().into_owned(),
            domains,
        })
    }
}

pub fn check() -> Option<HostsIssue> {
    check_path(&hosts_path())
}

/// Returns the blocking issue if launching with this account kind would be broken by `hosts`.
/// Redirecting `calvos.gg` breaks every account; redirecting Mojang/Xbox breaks Microsoft accounts.
pub fn blocking_for(microsoft: bool) -> Option<HostsIssue> {
    let issue = check()?;
    if microsoft || issue.domains.iter().any(|d| is_domain_match(d, "calvos.gg")) {
        Some(issue)
    } else {
        None
    }
}

pub fn block_message(issue: &HostsIssue) -> String {
    format!(
        "El archivo hosts bloquea el acceso a Minecraft: {}. Pulsa «Limpiar archivo hosts» para solucionarlo.",
        issue.domains.join(", ")
    )
}

/// Removes protected Minecraft/CalvosCraft entries from the system `hosts` file,
/// elevating privileges via the OS prompt when required.
pub fn repair() -> Result<Option<HostsIssue>, String> {
    let path = hosts_path();
    let raw = fs::read(&path)
        .map_err(|e| format!("No se ha podido leer el archivo hosts ({}): {e}", path.display()))?;
    let content = String::from_utf8_lossy(&raw);
    let (cleaned, domains) = clean_content(&content);
    if domains.is_empty() {
        return Ok(None);
    }

    // Fast path: writable without elevation.
    match fs::write(&path, cleaned.as_bytes()) {
        Ok(()) => {
            flush_dns();
            return Ok(check_path(&path));
        }
        Err(e) if e.kind() != ErrorKind::PermissionDenied => {
            return Err(format!("No se ha podido escribir el archivo hosts: {e}"));
        }
        Err(_) => {}
    }

    elevated_write(&path, cleaned.as_bytes())?;

    match check_path(&path) {
        None => Ok(None),
        Some(_) => Err(
            "No se han podido guardar los cambios en el archivo hosts. Acepta el aviso de permisos de administrador o edítalo manualmente."
                .into(),
        ),
    }
}

fn flush_dns() {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let _ = std::process::Command::new("ipconfig")
            .arg("/flushdns")
            .creation_flags(CREATE_NO_WINDOW)
            .output();
    }
}

fn elevated_write(target: &Path, cleaned: &[u8]) -> Result<(), String> {
    let tmp = crate::config::data_dir().join("hosts.clean.tmp");
    crate::net::write_atomic(&tmp, cleaned, true)
        .map_err(|e| format!("No se ha podido preparar el archivo hosts limpio: {e}"))?;

    let result = elevated_copy(&tmp, target);
    let _ = fs::remove_file(&tmp);
    result
}

#[cfg(windows)]
fn elevated_copy(src: &Path, target: &Path) -> Result<(), String> {
    use base64::Engine;
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let ps_quote = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let src_s = ps_quote(src);
    let dst_s = ps_quote(target);
    let bak_s = format!("{dst_s}.calvoscraft.bak");

    // WriteAllBytes updates the file in place so Windows preserves existing NTFS ACLs.
    let inner_script = format!(
        "$ErrorActionPreference = 'Stop'; \
         Copy-Item -LiteralPath '{dst_s}' -Destination '{bak_s}' -Force; \
         Set-ItemProperty -LiteralPath '{dst_s}' -Name IsReadOnly -Value $false; \
         $bytes = [System.IO.File]::ReadAllBytes('{src_s}'); \
         [System.IO.File]::WriteAllBytes('{dst_s}', $bytes); \
         ipconfig /flushdns | Out-Null"
    );
    let utf16: Vec<u8> = inner_script
        .encode_utf16()
        .flat_map(|u| u.to_le_bytes())
        .collect();
    let encoded = base64::engine::general_purpose::STANDARD.encode(utf16);

    let launcher_cmd = format!(
        "$p = Start-Process -FilePath 'powershell.exe' \
         -ArgumentList @('-NoProfile','-NonInteractive','-WindowStyle','Hidden','-EncodedCommand','{encoded}') \
         -Verb RunAs -Wait -PassThru; \
         exit $p.ExitCode"
    );

    let status = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &launcher_cmd])
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map_err(|e| format!("No se ha podido solicitar permisos de administrador: {e}"))?;

    if status.success() {
        Ok(())
    } else {
        Err("Se necesitan permisos de administrador para limpiar el archivo hosts.".into())
    }
}

#[cfg(target_os = "macos")]
fn elevated_copy(src: &Path, target: &Path) -> Result<(), String> {
    let sh_quote = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', r"'\''"));
    let shell_cmd = format!(
        "cp {dst} {bak} && cat {src} > {dst} && dscacheutil -flushcache",
        src = sh_quote(src),
        dst = sh_quote(target),
        bak = sh_quote(&PathBuf::from(format!("{}.calvoscraft.bak", target.display()))),
    );
    let apple_script = format!(
        "do shell script \"{}\" with administrator privileges",
        shell_cmd.replace('\\', "\\\\").replace('"', "\\\"")
    );
    let status = std::process::Command::new("osascript")
        .args(["-e", &apple_script])
        .status()
        .map_err(|e| format!("No se ha podido solicitar permisos de administrador: {e}"))?;

    if status.success() {
        Ok(())
    } else {
        Err("Se necesitan permisos de administrador para limpiar el archivo hosts.".into())
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn elevated_copy(src: &Path, target: &Path) -> Result<(), String> {
    let status = std::process::Command::new("pkexec")
        .args([
            "sh",
            "-c",
            "cp \"$2\" \"$2.calvoscraft.bak\" && cat \"$1\" > \"$2\"",
            "--",
            &src.to_string_lossy(),
            &target.to_string_lossy(),
        ])
        .status()
        .map_err(|_| {
            format!(
                "No se puede editar automáticamente {}. Elimina esas líneas con permisos de administrador.",
                target.display()
            )
        })?;

    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "Se necesitan permisos de administrador para limpiar {}.",
            target.display()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_and_cleans_hijacked_mojang_and_calvos_entries() {
        let input = "\
# Comentario normal\r\n\
127.0.0.1 localhost\r\n\
51.195.12.34 sessionserver.mojang.com authserver.mojang.com # EasyMC\r\n\
127.0.0.1 miweb.local api.minecraftservices.com.\r\n\
0.0.0.0 minecraft.calvos.gg\r\n\
192.168.1.50 servidor-casa\r\n";

        let (cleaned, domains) = clean_content(input);
        assert_eq!(
            domains,
            vec![
                "api.minecraftservices.com",
                "authserver.mojang.com",
                "minecraft.calvos.gg",
                "sessionserver.mojang.com",
            ]
        );
        assert_eq!(
            cleaned,
            "# Comentario normal\r\n127.0.0.1 localhost\r\n127.0.0.1 miweb.local\r\n192.168.1.50 servidor-casa\r\n"
        );
    }

    #[test]
    fn ignores_comments_and_unrelated_domains() {
        let input = "\
# 127.0.0.1 sessionserver.mojang.com\n\
127.0.0.1 localhost notmojang.com mycalvos.gg\n\
::1 localhost\n";
        let (cleaned, domains) = clean_content(input);
        assert!(domains.is_empty());
        assert_eq!(cleaned, input);
    }

    #[test]
    fn preserves_inline_comment_when_other_hosts_remain() {
        let input = "127.0.0.1 local.test user.auth.xboxlive.com # keep me\n";
        let (cleaned, domains) = clean_content(input);
        assert_eq!(domains, vec!["user.auth.xboxlive.com"]);
        assert_eq!(cleaned, "127.0.0.1 local.test # keep me\n");
    }
}
