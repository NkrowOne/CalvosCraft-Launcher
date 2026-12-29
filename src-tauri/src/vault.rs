//! Passwords and Microsoft tokens are only written to disk encrypted, with a key made for each computer.
//! On Windows the key is itself protected by the user's session; elsewhere only the user can read it.

use crate::config::data_dir;
use crate::net::write_atomic;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chacha20poly1305::aead::{Aead, AeadCore, KeyInit, OsRng};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use std::fs;
use std::io::ErrorKind;
use std::sync::OnceLock;

const SEALED: &str = "v2:";
const MASKED: &str = "v1:";
const NONCE_LEN: usize = 12;

#[cfg(windows)]
mod system {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    fn run(data: &[u8], protect: bool) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
        // SAFETY: `input` points to `data`, which outlives the call; Windows allocates `output`, freed below.
        unsafe {
            let call = if protect {
                CryptProtectData(&input, std::ptr::null(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
            } else {
                CryptUnprotectData(&input, std::ptr::null_mut(), std::ptr::null(), std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
            };
            if call == 0 {
                return None;
            }
            let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            LocalFree(output.pbData as _);
            Some(result)
        }
    }

    pub fn protect(data: &[u8]) -> Option<Vec<u8>> {
        run(data, true)
    }

    pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
        run(data, false)
    }
}

#[cfg(not(windows))]
mod system {
    pub fn protect(data: &[u8]) -> Option<Vec<u8>> {
        Some(data.to_vec())
    }

    pub fn unprotect(data: &[u8]) -> Option<Vec<u8>> {
        Some(data.to_vec())
    }
}

fn load_key() -> Option<Key> {
    let path = data_dir().join("vault.key");
    match fs::read(&path) {
        Ok(raw) => {
            if let Some(key) = system::unprotect(&raw).filter(|k| k.len() == 32) {
                return Some(*Key::from_slice(&key));
            }
        }
        Err(e) if e.kind() != ErrorKind::NotFound => return None, // Maybe busy: do not replace it
        Err(_) => {}
    }
    let key = ChaCha20Poly1305::generate_key(&mut OsRng);
    write_atomic(&path, &system::protect(&key)?, true).ok()?;
    Some(key)
}

fn cipher() -> Option<&'static ChaCha20Poly1305> {
    static CIPHER: OnceLock<Option<ChaCha20Poly1305>> = OnceLock::new();
    CIPHER.get_or_init(|| load_key().map(|k| ChaCha20Poly1305::new(&k))).as_ref()
}

/// How version 1.0.0 hid the passwords. Only to read them, and for a computer where the key cannot be kept.
fn mask(bytes: &[u8]) -> Vec<u8> {
    const MASK: &[u8] = b"CalvosCraft-Launcher-LocalVault-v1-gg.calvos";
    bytes.iter().enumerate().map(|(i, b)| b ^ MASK[i % MASK.len()]).collect()
}

fn unmask(enc: &str) -> Option<String> {
    String::from_utf8(mask(&B64.decode(enc).ok()?)).ok()
}

pub fn seal(plain: &str) -> String {
    let sealed = cipher().and_then(|cipher| {
        let nonce = ChaCha20Poly1305::generate_nonce(&mut OsRng);
        let text = cipher.encrypt(&nonce, plain.as_bytes()).ok()?;
        Some([nonce.as_slice(), &text].concat())
    });
    match sealed {
        Some(bytes) => format!("{SEALED}{}", B64.encode(bytes)),
        None => format!("{MASKED}{}", B64.encode(mask(plain.as_bytes()))),
    }
}

/// The outer `None` means that `stored` comes from version 1.0.0.
fn open(stored: &str) -> Option<Option<String>> {
    if let Some(enc) = stored.strip_prefix(MASKED) {
        return Some(unmask(enc));
    }
    let bytes = B64.decode(stored.strip_prefix(SEALED)?).unwrap_or_default();
    if bytes.len() <= NONCE_LEN {
        return Some(None);
    }
    let (nonce, text) = bytes.split_at(NONCE_LEN);
    let plain = cipher().and_then(|c| c.decrypt(Nonce::from_slice(nonce), text).ok());
    Some(plain.and_then(|p| String::from_utf8(p).ok()))
}

/// For `#[serde(with)]`: in memory in clear, on disk sealed.
macro_rules! sealed_field {
    ($name:ident, $from_1_0_0:expr) => {
        pub mod $name {
            use serde::{Deserialize, Deserializer, Serialize, Serializer};

            pub fn serialize<S: Serializer>(value: &Option<String>, s: S) -> Result<S::Ok, S::Error> {
                value.as_deref().map(super::seal).serialize(s)
            }

            pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
                let from_1_0_0: fn(&str) -> Option<String> = $from_1_0_0;
                let stored = Option::<String>::deserialize(d)?;
                Ok(stored.and_then(|s| super::open(&s).unwrap_or_else(|| from_1_0_0(&s))))
            }
        }
    };
}

sealed_field!(password, |s| super::unmask(s));
sealed_field!(token, |s| Some(s.to_string()));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_sealed_can_be_opened_and_is_not_readable() {
        let secret = "cla\"ve ñ 1234";
        let (a, b) = (seal(secret), seal(secret));
        assert!(a.starts_with(SEALED) && a != b && !a.contains("1234"));
        assert_eq!(open(&a), Some(Some(secret.into())));
        assert_eq!(open(&format!("{MASKED}{}", B64.encode(mask(secret.as_bytes())))), Some(Some(secret.into())));
    }

    #[test]
    fn what_has_been_changed_is_not_opened() {
        let mut bytes = B64.decode(&seal("secreto")[SEALED.len()..]).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        assert_eq!(open(&format!("{SEALED}{}", B64.encode(bytes))), Some(None));
        assert_eq!(open("v2:"), Some(None));
    }

    #[test]
    fn the_key_is_kept_and_protected() {
        seal("x");
        let raw = fs::read(data_dir().join("vault.key")).unwrap();
        assert_eq!(system::unprotect(&raw).unwrap().len(), 32);
        assert_eq!(raw.len() == 32, !cfg!(windows));
    }
}
