use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OrganizerSettingsDto {
    pub server_url: String,
    pub has_token: bool,
    pub enabled: bool,
    pub last_sync_ms: Option<f64>,
    pub last_error: String,
}

#[derive(Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OrganizerSettingsInput {
    pub server_url: String,
    pub token: Option<String>,
    pub enabled: bool,
}

pub struct OutboxItem {
    pub id: String,
    pub key: String,
    pub kind: String,
    pub body: String,
}
