//! Log redaction and the private link capture used by local tests.
//!
//! Operational lines name the kind, the opaque notification reference and a
//! status. They never carry an address, token, code or URL.

use std::{io::Write, path::Path};

use crate::resend::{LegacyTemplate, Locale};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MailKind {
    Verification,
    PasswordReset,
    InternalInvitation,
    ApplicationResult,
}

impl MailKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Verification => "verification",
            Self::PasswordReset => "password-reset",
            Self::InternalInvitation => "internal-invitation",
            Self::ApplicationResult => "application-result",
        }
    }

    pub fn parse(label: &str) -> Option<Self> {
        [
            Self::Verification,
            Self::PasswordReset,
            Self::InternalInvitation,
            Self::ApplicationResult,
        ]
        .into_iter()
        .find(|kind| kind.label() == label)
    }

    pub fn template(self, locale: Locale) -> LegacyTemplate {
        match self {
            Self::Verification => LegacyTemplate::Verification(locale),
            Self::PasswordReset => LegacyTemplate::PasswordReset(locale),
            Self::InternalInvitation => LegacyTemplate::InternalInvitation,
            Self::ApplicationResult => LegacyTemplate::ApplicationResult(locale),
        }
    }

    pub fn log(self, reference: &str, status: &str, attempt: i64) {
        eprintln!(
            "[mail] kind={} notification={reference} status={status} attempt={attempt}",
            self.label()
        );
    }

    /// Writes the link to `HUB_LOCAL_MAIL_DIR` when the link points at a local
    /// origin. Returns the resulting notification status.
    pub fn capture(self, link: &str) -> &'static str {
        match std::env::var_os("HUB_LOCAL_MAIL_DIR") {
            Some(directory) if is_local_link(link) && !directory.is_empty() => {
                if write_link(Path::new(&directory), self.label(), link).is_ok() {
                    "local_captured"
                } else {
                    "local_capture_failed"
                }
            }
            _ => "unconfigured",
        }
    }
}

pub fn is_local_link(link: &str) -> bool {
    url::Url::parse(link).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https")
            && url.host_str().is_some_and(|host| {
                host == "localhost" || host == "127.0.0.1" || host.ends_with(".localhost")
            })
    })
}

fn write_link(directory: &Path, kind: &str, link: &str) -> std::io::Result<()> {
    let mut file = tempfile::Builder::new()
        .prefix(&format!("{kind}-"))
        .suffix(".partial")
        .tempfile_in(directory)?;
    writeln!(file, "{link}")?;
    let ready = file.path().with_extension("txt");
    file.persist_noclobber(ready).map_err(|error| error.error)?;
    Ok(())
}
