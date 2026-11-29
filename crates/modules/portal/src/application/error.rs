use kemxtri_kernel::message::Message;
use kemxtri_portal_core::price::PriceError;

#[derive(Debug, thiserror::Error)]
pub enum PortalError {
    #[error("enter an HTTPS server URL or http://localhost")]
    ServerUrl,
    #[error("enter a device token")]
    Token,
    #[error("save a price draft before publishing")]
    NoDraft,
    #[error(transparent)]
    Price(#[from] PriceError),
    #[error("portal storage error: {0}")]
    Storage(String),
}

impl PortalError {
    pub fn message(&self) -> Message {
        match self {
            Self::ServerUrl => Message::new("error.portal.serverUrl"),
            Self::Token => Message::new("error.portal.token"),
            Self::NoDraft => Message::new("error.portal.noDraft"),
            Self::Price(error) => error.message(),
            Self::Storage(detail) => Message::new("error.storage").with("detail", detail.as_str()),
        }
    }
}

impl From<rusqlite::Error> for PortalError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Storage(error.to_string())
    }
}

impl From<serde_json::Error> for PortalError {
    fn from(error: serde_json::Error) -> Self {
        Self::Storage(error.to_string())
    }
}
