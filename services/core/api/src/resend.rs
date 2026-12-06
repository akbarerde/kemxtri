//! Resend's send contract. Callers own durable storage, leases and webhook verification.

use std::time::Duration;

use serde_json::{Value, json};
use uuid::Uuid;

const SEND_URL: &str = "https://api.resend.com/emails";
const SEND_TIMEOUT_SECONDS: u64 = 10;
const IDEMPOTENCY_SECONDS: u64 = 24 * 60 * 60;

/// Revision of the frozen legacy templates below.
pub const TEMPLATE_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Locale {
    Indonesian,
    English,
}

impl Locale {
    pub fn code(self) -> &'static str {
        match self {
            Self::Indonesian => "id",
            Self::English => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "id" => Some(Self::Indonesian),
            "en" => Some(Self::English),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub enum LegacyTemplate {
    Verification(Locale),
    PasswordReset(Locale),
    InternalInvitation,
    ApplicationResult(Locale),
}

pub struct RenderedEmail {
    pub version: u16,
    pub subject: String,
    pub text: String,
}

impl LegacyTemplate {
    pub fn render(self, link: &str, invitation_name: &str) -> RenderedEmail {
        let (subject, text) = match self {
            Self::Verification(Locale::Indonesian) => (
                "Verifikasi alamat email KEMXTRI Anda",
                format!("Konfirmasi alamat email KEMXTRI Anda\n\n{link}"),
            ),
            Self::Verification(Locale::English) => (
                "Verify your KEMXTRI email address",
                format!("Confirm your KEMXTRI email address\n\n{link}"),
            ),
            Self::PasswordReset(Locale::Indonesian) => (
                "Atur ulang kata sandi KEMXTRI",
                format!("Atur ulang kata sandi KEMXTRI Anda\n\n{link}"),
            ),
            Self::PasswordReset(Locale::English) => (
                "Reset your KEMXTRI password",
                format!("Reset your KEMXTRI password\n\n{link}"),
            ),
            Self::ApplicationResult(Locale::Indonesian) => (
                "Hasil pengajuan organizer KEMXTRI Anda",
                format!(
                    "Pengajuan organizer Anda sudah ditinjau. Masuk untuk melihat hasil dan alasannya:

{link}"
                ),
            ),
            Self::ApplicationResult(Locale::English) => (
                "Your KEMXTRI organizer application result",
                format!(
                    "Your organizer application has been reviewed. Sign in to see the result and the reason:

{link}"
                ),
            ),
            Self::InternalInvitation => (
                "You're invited to KEMXTRI / Anda diundang ke KEMXTRI",
                format!(
                    "Hi {invitation_name},\n\nSet your KEMXTRI password to sign in to Console and Studio:\n{link}\n\n\
                     Halo {invitation_name},\n\nAtur kata sandi KEMXTRI Anda untuk masuk ke Console dan Studio:\n{link}\n"
                ),
            ),
        };
        RenderedEmail {
            version: TEMPLATE_VERSION,
            subject: subject.into(),
            text,
        }
    }
}

/// Keep one snapshot per logical delivery and protect it as mail content.
/// Reuse its ID and exact payload across retries, including after a template rollout.
pub struct PreparedEmail {
    notification_id: Uuid,
    template_version: u16,
    payload: String,
    expires_at_seconds: Option<u64>,
}

pub struct SendRequest<'a> {
    pub idempotency_key: &'a str,
    pub payload: &'a str,
}

pub struct SendResponse {
    pub status_code: u16,
    pub retry_after_seconds: Option<u64>,
    pub body: Value,
}

pub struct TransportFailure;

pub trait Transport {
    fn post_email(&mut self, request: SendRequest<'_>) -> Result<SendResponse, TransportFailure>;
}

pub struct HttpTransport {
    agent: ureq::Agent,
    api_key: String,
}

impl HttpTransport {
    pub fn new(api_key: String) -> Self {
        Self {
            agent: ureq::Agent::config_builder()
                .http_status_as_error(false)
                .https_only(true)
                .max_redirects(0)
                .timeout_global(Some(Duration::from_secs(SEND_TIMEOUT_SECONDS)))
                .build()
                .into(),
            api_key,
        }
    }
}

impl Transport for HttpTransport {
    fn post_email(&mut self, request: SendRequest<'_>) -> Result<SendResponse, TransportFailure> {
        let mut response = self
            .agent
            .post(SEND_URL)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header(
                "User-Agent",
                concat!("kemxtri-core/", env!("CARGO_PKG_VERSION")),
            )
            .header("Content-Type", "application/json")
            .header("Idempotency-Key", request.idempotency_key)
            .send(request.payload)
            .map_err(|_| TransportFailure)?;
        let status_code = response.status().as_u16();
        let retry_after_seconds = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse().ok());
        let body = response
            .body_mut()
            .with_config()
            .limit(8192)
            .read_json()
            .unwrap_or(Value::Null);
        Ok(SendResponse {
            status_code,
            retry_after_seconds,
            body,
        })
    }
}

#[derive(Clone, Copy)]
pub struct PreviousAttempts {
    pub first_at_seconds: u64,
    pub may_have_sent: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryReason {
    Transport,
    ProviderUnavailable,
    Concurrent,
    RateLimited,
    MissingProviderId,
    /// The provider refused our credentials or sender. Fix the configuration, then it succeeds.
    Configuration,
}

impl RetryReason {
    pub fn may_have_sent(self) -> bool {
        !matches!(self, Self::RateLimited | Self::Configuration)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendOutcome {
    Accepted(Uuid),
    Retry {
        reason: RetryReason,
        after_seconds: Option<u64>,
    },
    PayloadConflict,
    QuotaExceeded,
    Rejected(u16),
    Expired,
    Reconcile,
}

/// Safe operational metadata. Provider bodies, headers and the snapshot stay out of it.
#[derive(Debug, PartialEq, Eq)]
pub struct SendReport {
    pub notification_id: Uuid,
    pub template_version: u16,
    pub attempt: u32,
    pub outcome: SendOutcome,
}

impl PreparedEmail {
    pub fn new(
        notification_id: Uuid,
        from: &str,
        recipient: &str,
        rendered: RenderedEmail,
        expires_at_seconds: Option<u64>,
    ) -> Self {
        let payload = json!({
            "from": from, "to": [recipient], "subject": rendered.subject, "text": rendered.text,
        });
        Self::from_snapshot(
            notification_id,
            rendered.version,
            payload.to_string(),
            expires_at_seconds,
        )
    }

    /// Rehydrate the exact payload from trusted, protected delivery storage.
    pub fn from_snapshot(
        notification_id: Uuid,
        template_version: u16,
        payload: String,
        expires_at_seconds: Option<u64>,
    ) -> Self {
        Self {
            notification_id,
            template_version,
            payload,
            expires_at_seconds,
        }
    }

    /// Sensitive serialized provider payload for protected delivery storage.
    pub fn snapshot(&self) -> &str {
        &self.payload
    }

    pub fn idempotency_key(&self) -> String {
        format!("kemxtri-email/{}", self.notification_id)
    }

    pub fn send(
        &self,
        transport: &mut impl Transport,
        now_seconds: u64,
        attempt: u32,
        previous: Option<PreviousAttempts>,
    ) -> SendReport {
        let latest_finish = now_seconds.saturating_add(SEND_TIMEOUT_SECONDS);
        // Only a request that may have reached Resend can be a duplicate. After refusals
        // that never sent anything (bad key or sender), the old key window is irrelevant.
        let outside_window = previous.is_some_and(|previous| {
            previous.may_have_sent
                && (now_seconds < previous.first_at_seconds
                    || latest_finish
                        >= previous
                            .first_at_seconds
                            .saturating_add(IDEMPOTENCY_SECONDS))
        });
        let outcome = if outside_window || attempt == 0 || (attempt > 1 && previous.is_none()) {
            SendOutcome::Reconcile
        } else if self
            .expires_at_seconds
            .is_some_and(|expiry| latest_finish >= expiry)
        {
            if previous.is_some_and(|previous| previous.may_have_sent) {
                SendOutcome::Reconcile
            } else {
                SendOutcome::Expired
            }
        } else {
            let request = SendRequest {
                idempotency_key: &self.idempotency_key(),
                payload: &self.payload,
            };
            match transport.post_email(request) {
                Ok(response) => classify(response),
                Err(TransportFailure) => retry(RetryReason::Transport, None),
            }
        };
        SendReport {
            notification_id: self.notification_id,
            template_version: self.template_version,
            attempt,
            outcome,
        }
    }
}

fn retry(reason: RetryReason, after_seconds: Option<u64>) -> SendOutcome {
    SendOutcome::Retry {
        reason,
        after_seconds,
    }
}

fn classify(response: SendResponse) -> SendOutcome {
    let name = response.body.get("name").and_then(Value::as_str);
    match (response.status_code, name) {
        (200..=299, _) => response
            .body
            .get("id")
            .and_then(Value::as_str)
            .and_then(|id| Uuid::try_parse(id).ok())
            .map_or_else(
                || retry(RetryReason::MissingProviderId, None),
                SendOutcome::Accepted,
            ),
        (409, Some("concurrent_idempotent_requests")) => retry(RetryReason::Concurrent, None),
        (409, Some("invalid_idempotent_request")) => SendOutcome::PayloadConflict,
        (429, Some("daily_quota_exceeded" | "monthly_quota_exceeded")) => {
            SendOutcome::QuotaExceeded
        }
        (401 | 403, _) | (422, Some("invalid_from_address")) => {
            retry(RetryReason::Configuration, None)
        }
        (429, _) => retry(RetryReason::RateLimited, response.retry_after_seconds),
        (500..=599, _) => retry(
            RetryReason::ProviderUnavailable,
            response.retry_after_seconds,
        ),
        (status, _) => SendOutcome::Rejected(status),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryStatus {
    Accepted,
    Delayed,
    Delivered,
    Bounced,
    Failed,
    Suppressed,
    Complained,
}

impl DeliveryStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Delayed => "delayed",
            Self::Delivered => "delivered",
            Self::Bounced => "bounced",
            Self::Failed => "failed",
            Self::Suppressed => "suppressed",
            Self::Complained => "complained",
        }
    }

    pub fn parse(label: &str) -> Option<Self> {
        [
            Self::Accepted,
            Self::Delayed,
            Self::Delivered,
            Self::Bounced,
            Self::Failed,
            Self::Suppressed,
            Self::Complained,
        ]
        .into_iter()
        .find(|status| status.as_str() == label)
    }
}

/// Apply only events the inbox has authenticated and matched to this send.
#[derive(Debug, PartialEq, Eq)]
pub struct Delivery {
    pub provider_id: Uuid,
    pub status: DeliveryStatus,
    pub last_event_ms: Option<i64>,
}

impl Delivery {
    pub fn accepted(provider_id: Uuid) -> Self {
        Self {
            provider_id,
            status: DeliveryStatus::Accepted,
            last_event_ms: None,
        }
    }

    pub fn apply_verified(&mut self, provider_id: Uuid, kind: &str, occurred_at_ms: i64) -> bool {
        use DeliveryStatus::*;

        if self.provider_id != provider_id
            || self.last_event_ms.is_some_and(|last| occurred_at_ms < last)
        {
            return false;
        }
        let next = match kind {
            "email.sent" => Accepted,
            "email.delivery_delayed" => Delayed,
            "email.delivered" => Delivered,
            "email.bounced" => Bounced,
            "email.failed" => Failed,
            "email.suppressed" => Suppressed,
            "email.complained" => Complained,
            _ => return false,
        };
        let allowed = match self.status {
            Accepted => true,
            Delayed => next != Accepted,
            Delivered => next == Complained,
            Bounced | Failed | Suppressed | Complained => false,
        };
        if !allowed {
            return false;
        }
        let changed = self.status != next;
        self.status = next;
        self.last_event_ms = Some(occurred_at_ms);
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_application_result_mail_links_to_the_page_and_states_no_outcome() {
        for (locale, subject) in [
            (Locale::Indonesian, "Hasil pengajuan organizer KEMXTRI Anda"),
            (Locale::English, "Your KEMXTRI organizer application result"),
        ] {
            let mail = LegacyTemplate::ApplicationResult(locale)
                .render("https://organizer.example.test/applications/o-1", "ignored");
            assert_eq!(
                (mail.version, mail.subject.as_str()),
                (TEMPLATE_VERSION, subject)
            );
            assert!(
                mail.text
                    .ends_with("https://organizer.example.test/applications/o-1")
            );
            let lower = mail.text.to_lowercase();
            for word in ["approved", "rejected", "disetujui", "ditolak", "ignored"] {
                assert!(!lower.contains(word), "{word} in {lower}");
            }
        }
    }
}
