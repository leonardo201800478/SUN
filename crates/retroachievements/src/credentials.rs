//! Encrypted storage for RetroAchievements session credentials (`username` + `token`).
//!
//! Passwords are NEVER stored on disk. On Windows, the session token payload is
//! encrypted with native Windows DPAPI (`CryptProtectData` / `CryptUnprotectData`
//! from `crypt32.dll`), bound to the current Windows user account (`CurrentUser`).

use std::fs;
use std::path::{Path, PathBuf};

/// RetroAchievements authenticated session token (password is never persisted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaCredentials {
    pub username: String,
    pub token: String,
}

/// Default encrypted credentials path: `%APPDATA%\SUN\ra_credentials.bin`.
pub fn default_credentials_path() -> PathBuf {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        PathBuf::from(appdata)
            .join("SUN")
            .join("ra_credentials.bin")
    } else {
        PathBuf::from("ra_credentials.bin")
    }
}

/// Encrypt and save `RaCredentials` to `path` using OS-level encryption (Windows DPAPI).
pub fn save_credentials(path: &Path, creds: &RaCredentials) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("Falha ao criar diretório de credenciais RA: {err}"))?;
    }
    let json = serde_json::json!({
        "username": creds.username,
        "token": creds.token,
    })
    .to_string();
    let encrypted = protect_bytes(json.as_bytes())?;
    fs::write(path, encrypted)
        .map_err(|err| format!("Falha ao gravar credenciais RA criptografadas: {err}"))
}

/// Load and decrypt `RaCredentials` from `path`. Returns `Ok(None)` if not saved yet.
pub fn load_credentials(path: &Path) -> Result<Option<RaCredentials>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let encrypted = fs::read(path)
        .map_err(|err| format!("Falha ao ler credenciais RA criptografadas: {err}"))?;
    let plain = unprotect_bytes(&encrypted)?;
    let text = String::from_utf8(plain)
        .map_err(|_| "Credenciais RA corrompidas (UTF-8 inválido).".to_owned())?;
    let value: serde_json::Value = serde_json::from_str(&text)
        .map_err(|_| "Credenciais RA corrompidas (JSON inválido).".to_owned())?;
    let username = value
        .get("username")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_owned();
    let token = value
        .get("token")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_owned();
    if username.is_empty() || token.is_empty() {
        return Ok(None);
    }
    Ok(Some(RaCredentials { username, token }))
}

/// Remove persisted credentials on logout.
pub fn clear_credentials(path: &Path) -> Result<(), String> {
    if path.exists() {
        fs::remove_file(path).map_err(|err| format!("Falha ao remover credenciais RA: {err}"))?;
    }
    Ok(())
}

#[cfg(windows)]
mod dpapi {
    use core::ffi::c_void;
    use core::ptr;

    #[repr(C)]
    struct DataBlob {
        cb_data: u32,
        pb_data: *mut u8,
    }

    const CRYPTPROTECT_UI_FORBIDDEN: u32 = 0x01;
    const ENTROPY: &[u8] = b"SUN-Emulator-V2-RetroAchievements-DPAPI-v1";

    #[link(name = "crypt32")]
    unsafe extern "system" {
        fn CryptProtectData(
            p_data_in: *const DataBlob,
            sz_data_descr: *const u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *const c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;

        fn CryptUnprotectData(
            p_data_in: *const DataBlob,
            ppsz_data_descr: *mut *mut u16,
            p_optional_entropy: *const DataBlob,
            pv_reserved: *mut c_void,
            p_prompt_struct: *const c_void,
            dw_flags: u32,
            p_data_out: *mut DataBlob,
        ) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LocalFree(h_mem: *mut c_void) -> *mut c_void;
    }

    pub fn protect(plain: &[u8]) -> Result<Vec<u8>, String> {
        let mut input = plain.to_vec();
        let mut entropy = ENTROPY.to_vec();
        let in_blob = DataBlob {
            cb_data: u32::try_from(input.len())
                .map_err(|_| "Payload de credenciais grande demais.".to_owned())?,
            pb_data: input.as_mut_ptr(),
        };
        let entropy_blob = DataBlob {
            cb_data: entropy.len() as u32,
            pb_data: entropy.as_mut_ptr(),
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };

        // SAFETY: Valid pointers to stack/vec buffers; output buffer freed with LocalFree.
        let ok = unsafe {
            CryptProtectData(
                &in_blob,
                ptr::null(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 || out_blob.pb_data.is_null() {
            return Err("Windows DPAPI CryptProtectData falhou.".to_owned());
        }
        // SAFETY: CryptProtectData allocated cb_data bytes at pb_data.
        let result = unsafe {
            let slice = core::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(out_blob.pb_data.cast());
            vec
        };
        Ok(result)
    }

    pub fn unprotect(cipher: &[u8]) -> Result<Vec<u8>, String> {
        let mut input = cipher.to_vec();
        let mut entropy = ENTROPY.to_vec();
        let in_blob = DataBlob {
            cb_data: u32::try_from(input.len())
                .map_err(|_| "Arquivo de credenciais inválido.".to_owned())?,
            pb_data: input.as_mut_ptr(),
        };
        let entropy_blob = DataBlob {
            cb_data: entropy.len() as u32,
            pb_data: entropy.as_mut_ptr(),
        };
        let mut out_blob = DataBlob {
            cb_data: 0,
            pb_data: ptr::null_mut(),
        };

        // SAFETY: Valid pointers; output buffer freed with LocalFree.
        let ok = unsafe {
            CryptUnprotectData(
                &in_blob,
                ptr::null_mut(),
                &entropy_blob,
                ptr::null_mut(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out_blob,
            )
        };
        if ok == 0 || out_blob.pb_data.is_null() {
            return Err(
                "Windows DPAPI CryptUnprotectData falhou (usuário ou arquivo inválido).".to_owned(),
            );
        }
        // SAFETY: CryptUnprotectData allocated cb_data bytes at pb_data.
        let result = unsafe {
            let slice = core::slice::from_raw_parts(out_blob.pb_data, out_blob.cb_data as usize);
            let vec = slice.to_vec();
            LocalFree(out_blob.pb_data.cast());
            vec
        };
        Ok(result)
    }
}

pub fn protect_bytes(plain: &[u8]) -> Result<Vec<u8>, String> {
    #[cfg(windows)]
    {
        dpapi::protect(plain)
    }
    #[cfg(not(windows))]
    {
        // Deterministic obfuscation fallback on non-Windows CI hosts.
        Ok(plain.iter().map(|b| b ^ 0xA5).collect())
    }
}

pub fn unprotect_bytes(cipher: &[u8]) -> Result<Vec<u8>, String> {
    #[cfg(windows)]
    {
        dpapi::unprotect(cipher)
    }
    #[cfg(not(windows))]
    {
        Ok(cipher.iter().map(|b| b ^ 0xA5).collect())
    }
}
