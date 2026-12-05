//! What the desktop apps (Console, Studio) keep on the PC for signing in to
//! `kemxtri-server`: the session token in the OS keychain (Windows
//! Credential Manager), and, in a small settings file, the device id and the
//! server URL. No database credentials ever live here.

mod browser;
pub use browser::{retry_browser_logout, sign_in_browser, sign_out_browser};

use std::fs;
use std::path::Path;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The settings file inside an app's data folder.
pub const SETTINGS_FILE: &str = "settings.json";

/// The keychain account that holds the token.
const ACCOUNT: &str = "session";
static SETTINGS_WRITE: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize)]
struct Credential {
    server: String,
    token: String,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    server_url: Option<String>,
}

fn entry(app_id: &str) -> Result<keyring::Entry, String> {
    keyring::Entry::new(&format!("KEMXTRI {app_id}"), ACCOUNT).map_err(|e| e.to_string())
}

/// The saved session token of `app_id` (`"Console"`, `"Studio"`), if any.
pub fn get_session(app_id: &str, server: &str) -> Result<Option<String>, String> {
    match entry(app_id)?.get_password() {
        Ok(saved) if saved.starts_with('{') => {
            let credential: Credential = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
            Ok((credential.server == server).then_some(credential.token))
        }
        // A bare token from an earlier build has no issuing server. The next
        // sign-in replaces it with a credential bound to the current address.
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Saves the session token of `app_id`, replacing the old one.
pub fn set_session(app_id: &str, server: &str, token: &str) -> Result<(), String> {
    let saved = serde_json::to_string(&Credential {
        server: server.to_owned(),
        token: token.to_owned(),
    })
    .map_err(|e| e.to_string())?;
    entry(app_id)?
        .set_password(&saved)
        .map_err(|e| e.to_string())
}

/// Removes the session token of `app_id`. Nothing saved is not an error.
pub fn clear_session(app_id: &str) -> Result<(), String> {
    match entry(app_id)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

fn read(data_dir: &Path) -> Settings {
    fs::read_to_string(data_dir.join(SETTINGS_FILE))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn write(data_dir: &Path, settings: &Settings) -> Result<(), String> {
    fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    let temp = data_dir.join(format!("{SETTINGS_FILE}.tmp"));
    fs::write(&temp, text).map_err(|e| e.to_string())?;
    fs::rename(&temp, data_dir.join(SETTINGS_FILE)).map_err(|e| e.to_string())
}

/// This PC's device id (a UUID v7), made on first use and kept in the
/// settings file. Sent to the server as `X-Device-Id`.
pub fn device_id(data_dir: &Path) -> String {
    let _guard = SETTINGS_WRITE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut settings = read(data_dir);
    if let Some(id) = settings
        .device_id
        .as_deref()
        .filter(|id| uuid::Uuid::parse_str(id).is_ok())
    {
        return id.to_owned();
    }
    let id = uuid::Uuid::now_v7().to_string();
    settings.device_id = Some(id.clone());
    // A read-only folder still gets a working id for this run.
    let _ = write(data_dir, &settings);
    id
}

/// The server URL setting, or `default` when none is saved.
pub fn server_url(data_dir: &Path, default: &str) -> String {
    read(data_dir)
        .server_url
        .filter(|url| !url.is_empty())
        .unwrap_or_else(|| default.to_owned())
}

/// Saves the server URL setting; an empty value goes back to the default.
pub fn set_server_url(
    data_dir: &Path,
    app_id: &str,
    default: &str,
    url: &str,
) -> Result<(), String> {
    let _guard = SETTINGS_WRITE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut settings = read(data_dir);
    let url = url.trim().trim_end_matches('/');
    let next = if url.is_empty() { default } else { url };
    if settings.server_url.as_deref().unwrap_or(default) != next {
        clear_session(app_id)?;
    }
    settings.server_url = (!url.is_empty()).then(|| url.to_owned());
    write(data_dir, &settings)
}

/// Eight hex characters naming a data folder. When an app runs on a
/// replaced data folder (`KEMXTRI_DATA_DIR`), its identifier and keychain
/// entry carry this suffix, so that run neither takes over nor overwrites
/// the one on the normal folder.
pub fn folder_tag(data_dir: &Path) -> String {
    let text = data_dir.to_string_lossy().to_lowercase();
    let digest = Sha256::digest(text.as_bytes());
    digest[..4].iter().map(|b| format!("{b:02x}")).collect()
}
