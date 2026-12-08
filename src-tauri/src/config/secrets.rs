const CREDENTIAL_PREFIX: &str = "OpenCluely:BYOK:";

#[cfg(target_os = "windows")]
mod imp {
    use super::CREDENTIAL_PREFIX;
    use std::slice;
    use windows::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
        CredReadW, CredWriteW,
    };
    use windows::core::{HSTRING, PWSTR};

    fn target_name(provider: &str) -> String {
        format!(
            "{CREDENTIAL_PREFIX}{}",
            provider.trim().to_ascii_lowercase()
        )
    }

    pub fn store_api_key(provider: &str, secret: &str) -> Result<(), String> {
        let trimmed = secret.trim();
        if trimmed.is_empty() {
            return delete_api_key(provider);
        }

        let target = HSTRING::from(target_name(provider));
        let mut secret_bytes = trimmed.as_bytes().to_vec();
        let user = HSTRING::from("opencluely-local-user");

        let cred = CREDENTIALW {
            Flags: Default::default(),
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(target.as_ptr().cast_mut()),
            Comment: PWSTR::null(),
            LastWritten: Default::default(),
            CredentialBlobSize: secret_bytes.len() as u32,
            CredentialBlob: secret_bytes.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            AttributeCount: 0,
            Attributes: std::ptr::null_mut(),
            TargetAlias: PWSTR::null(),
            UserName: PWSTR(user.as_ptr().cast_mut()),
        };

        unsafe { CredWriteW(&cred, 0) }
            .map_err(|e| format!("CredWriteW failed for provider `{provider}`: {e}"))
    }

    pub fn load_api_key(provider: &str) -> Option<String> {
        let target = HSTRING::from(target_name(provider));
        let mut cred_ptr: *mut CREDENTIALW = std::ptr::null_mut();

        let ok = unsafe { CredReadW(&target, CRED_TYPE_GENERIC, None, &mut cred_ptr) };
        if ok.is_err() || cred_ptr.is_null() {
            return None;
        }

        let extracted = unsafe {
            let cred = &*cred_ptr;
            if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
                None
            } else {
                let bytes =
                    slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
                String::from_utf8(bytes.to_vec()).ok()
            }
        };
        unsafe {
            CredFree(cred_ptr.cast());
        }
        extracted.filter(|s| !s.is_empty())
    }

    pub fn delete_api_key(provider: &str) -> Result<(), String> {
        let target = HSTRING::from(target_name(provider));
        let _ = unsafe { CredDeleteW(&target, CRED_TYPE_GENERIC, None) };
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::CREDENTIAL_PREFIX;
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, OnceLock};

    static SECRETS_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

    fn lock() -> &'static Mutex<()> {
        SECRETS_LOCK.get_or_init(|| Mutex::new(()))
    }

    fn key_name(provider: &str) -> String {
        format!(
            "{CREDENTIAL_PREFIX}{}",
            provider.trim().to_ascii_lowercase()
        )
    }

    fn secrets_file_path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(std::env::temp_dir);
        base.join("dev.opencluely.app").join("secrets.json")
    }

    fn read_map(path: &Path) -> BTreeMap<String, String> {
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<BTreeMap<String, String>>(&raw).ok())
            .unwrap_or_default()
    }

    fn write_map(path: &Path, map: &BTreeMap<String, String>) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed creating secrets directory: {e}"))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(parent, fs::Permissions::from_mode(0o700));
            }
        }
        let body = serde_json::to_string_pretty(map)
            .map_err(|e| format!("failed serializing secrets: {e}"))?;
        fs::write(path, body).map_err(|e| format!("failed writing secrets: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn store_api_key(provider: &str, secret: &str) -> Result<(), String> {
        let trimmed = secret.trim();
        if trimmed.is_empty() {
            return delete_api_key(provider);
        }
        let _guard = lock()
            .lock()
            .map_err(|_| "secrets lock poisoned".to_string())?;
        let path = secrets_file_path();
        let mut map = read_map(&path);
        map.insert(key_name(provider), trimmed.to_string());
        write_map(&path, &map)
    }

    pub fn load_api_key(provider: &str) -> Option<String> {
        let _guard = lock().lock().ok()?;
        let path = secrets_file_path();
        let map = read_map(&path);
        map.get(&key_name(provider))
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    pub fn delete_api_key(provider: &str) -> Result<(), String> {
        let _guard = lock()
            .lock()
            .map_err(|_| "secrets lock poisoned".to_string())?;
        let path = secrets_file_path();
        if !path.exists() {
            return Ok(());
        }
        let mut map = read_map(&path);
        if map.remove(&key_name(provider)).is_some() {
            write_map(&path, &map)?;
        }
        Ok(())
    }
}

/// Persists a provider API key inside Windows Credential Manager (Windows) or user-only `0600` local store (Linux/macOS).
pub fn store_api_key(provider: &str, secret: &str) -> Result<(), String> {
    imp::store_api_key(provider, secret)
}

/// Retrieves a stored provider API key if configured.
pub fn load_api_key(provider: &str) -> Option<String> {
    imp::load_api_key(provider)
}

/// Removes a stored provider API key.
pub fn delete_api_key(provider: &str) -> Result<(), String> {
    imp::delete_api_key(provider)
}

/// Redacts common API key prefixes and bearer secrets before writing diagnostics or logs.
pub fn redact_sensitive_tokens(text: &str) -> String {
    text.split_whitespace()
        .map(|token| {
            let lower = token.to_ascii_lowercase();
            if token.starts_with("AIza")
                || token.starts_with("sk-")
                || token.starts_with("gsk_")
                || lower.starts_with("bearer=")
            {
                "[REDACTED]".to_string()
            } else {
                token.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redact_sensitive_tokens_masks_provider_secrets() {
        let msg = "Authorization failed using AIzaSyTest123456 and sk-proj-abc123 on endpoint";
        let sanitized = redact_sensitive_tokens(msg);
        assert!(!sanitized.contains("AIzaSyTest123456"));
        assert!(!sanitized.contains("sk-proj-abc123"));
        assert!(sanitized.contains("[REDACTED]"));
    }
}
