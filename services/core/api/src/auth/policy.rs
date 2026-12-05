//! Pilot session limits and the ownership check for legacy account linking.

use std::time::{Duration, SystemTime};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionApp {
    Main,
    Organizer,
    Team,
    Console,
    Studio,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionTransport {
    HostCookie,
    Bearer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SessionProfile {
    pub transport: SessionTransport,
    pub absolute_lifetime: Duration,
    pub idle_timeout: Option<Duration>,
}

impl SessionApp {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Organizer => "organizer",
            Self::Team => "team",
            Self::Console => "console",
            Self::Studio => "studio",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "main" => Some(Self::Main),
            "organizer" => Some(Self::Organizer),
            "team" => Some(Self::Team),
            "console" => Some(Self::Console),
            "studio" => Some(Self::Studio),
            _ => None,
        }
    }

    pub const fn profile(self) -> SessionProfile {
        let transport = match self {
            Self::Main | Self::Organizer | Self::Team => SessionTransport::HostCookie,
            Self::Console | Self::Studio => SessionTransport::Bearer,
        };
        match self {
            Self::Main => SessionProfile {
                transport,
                absolute_lifetime: Duration::from_secs(7 * 24 * 60 * 60),
                idle_timeout: None,
            },
            Self::Organizer | Self::Team | Self::Console | Self::Studio => SessionProfile {
                transport,
                absolute_lifetime: Duration::from_secs(8 * 60 * 60),
                idle_timeout: Some(Duration::from_secs(30 * 60)),
            },
        }
    }

    /// `self` is the session's bound app. Only recorded user activity extends idle time.
    pub fn accepts(
        self,
        requested_app: Self,
        authenticated_at: SystemTime,
        last_user_activity: SystemTime,
        now: SystemTime,
    ) -> bool {
        let profile = self.profile();
        self == requested_app
            && now
                .duration_since(authenticated_at)
                .is_ok_and(|age| age < profile.absolute_lifetime)
            && profile.idle_timeout.is_none_or(|limit| {
                last_user_activity >= authenticated_at
                    && now
                        .duration_since(last_user_activity)
                        .is_ok_and(|idle| idle < limit)
            })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OidcIdentity<'a> {
    pub issuer: &'a str,
    pub subject: &'a str,
}

pub struct LegacyAccount<'a> {
    pub id: &'a str,
    pub verified: bool,
    pub disabled: bool,
    pub has_password: bool,
    pub google_subject: Option<&'a str>,
    pub google_subject_proven: bool,
}

pub enum OwnershipEvidence<'a> {
    LegacyPassword,
    GoogleSubject(&'a str),
    ReviewedRecovery,
}

/// Construct after the server validates the OIDC login and verifies the legacy proof.
pub struct VerifiedLinkProof<'a> {
    pub legacy_id: &'a str,
    pub identity: OidcIdentity<'a>,
    pub evidence: OwnershipEvidence<'a>,
}

/// The cutover transaction must consume the proof once, resolve collisions and revoke old sessions.
pub fn has_link_ownership(
    account: &LegacyAccount<'_>,
    identity: OidcIdentity<'_>,
    proof: Option<&VerifiedLinkProof<'_>>,
) -> bool {
    let Some(proof) = proof else {
        return false;
    };
    if account.disabled
        || account.id.is_empty()
        || identity.issuer.is_empty()
        || identity.subject.is_empty()
        || proof.legacy_id != account.id
        || proof.identity != identity
    {
        return false;
    }
    match proof.evidence {
        OwnershipEvidence::LegacyPassword => account.verified && account.has_password,
        OwnershipEvidence::GoogleSubject(subject) => {
            account.verified
                && account.google_subject_proven
                && !subject.is_empty()
                && account.google_subject == Some(subject)
        }
        OwnershipEvidence::ReviewedRecovery => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;

    const WORK_APPS: [SessionApp; 4] = [
        SessionApp::Organizer,
        SessionApp::Team,
        SessionApp::Console,
        SessionApp::Studio,
    ];

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    #[test]
    fn main_requires_login_at_seven_days() {
        let app = SessionApp::Main;
        assert_eq!(app.profile().transport, SessionTransport::HostCookie);
        assert!(app.accepts(app, at(0), at(0), at(604_799)));
        assert!(!app.accepts(app, at(0), at(604_799), at(604_800)));
    }

    #[test]
    fn work_apps_enforce_idle_and_absolute_limits() {
        for app in WORK_APPS {
            let transport = match app {
                SessionApp::Organizer | SessionApp::Team => SessionTransport::HostCookie,
                _ => SessionTransport::Bearer,
            };
            assert_eq!(app.profile().transport, transport);
            assert!(app.accepts(app, at(0), at(0), at(1_799)), "{app:?}");
            assert!(!app.accepts(app, at(0), at(0), at(1_800)), "{app:?}");
            assert!(app.accepts(app, at(0), at(28_790), at(28_799)), "{app:?}");
            assert!(!app.accepts(app, at(0), at(28_799), at(28_800)), "{app:?}");
            assert!(app.accepts(app, at(0), at(1_799), at(1_800)), "{app:?}");
        }
    }

    #[test]
    fn session_denies_wrong_app_or_inconsistent_clock() {
        let app = SessionApp::Console;
        assert!(!app.accepts(SessionApp::Studio, at(0), at(0), at(30)));
        assert!(!app.accepts(app, at(31), at(31), at(30)));
        assert!(!app.accepts(app, at(0), at(31), at(30)));
        assert!(!app.accepts(app, at(1), at(0), at(30)));
    }

    const IDENTITY: OidcIdentity<'static> = OidcIdentity {
        issuer: "https://identity.example.test",
        subject: "oidc-password",
    };

    #[test]
    fn password_or_reviewed_recovery_must_bind_both_accounts() {
        let mut account = LegacyAccount {
            id: "legacy-password",
            verified: true,
            disabled: false,
            has_password: true,
            google_subject: None,
            google_subject_proven: false,
        };
        let mut proof = VerifiedLinkProof {
            legacy_id: account.id,
            identity: IDENTITY,
            evidence: OwnershipEvidence::LegacyPassword,
        };
        assert!(!has_link_ownership(&account, IDENTITY, None));
        assert!(has_link_ownership(&account, IDENTITY, Some(&proof)));
        let other_issuer = OidcIdentity {
            issuer: "https://other-identity.example.test",
            ..IDENTITY
        };
        assert!(!has_link_ownership(&account, other_issuer, Some(&proof)));
        let other_subject = OidcIdentity {
            subject: "oidc-other",
            ..IDENTITY
        };
        assert!(!has_link_ownership(&account, other_subject, Some(&proof)));
        proof.legacy_id = "legacy-staff";
        assert!(!has_link_ownership(&account, IDENTITY, Some(&proof)));
        proof.legacy_id = account.id;
        account.verified = false;
        assert!(!has_link_ownership(&account, IDENTITY, Some(&proof)));
        account.verified = true;
        account.has_password = false;
        assert!(!has_link_ownership(&account, IDENTITY, Some(&proof)));
        proof.evidence = OwnershipEvidence::ReviewedRecovery;
        assert!(has_link_ownership(&account, IDENTITY, Some(&proof)));
        account.disabled = true;
        assert!(!has_link_ownership(&account, IDENTITY, Some(&proof)));
    }

    #[test]
    fn google_proof_requires_a_proven_subject_already_recorded() {
        let mut account = LegacyAccount {
            id: "legacy-google",
            verified: true,
            disabled: false,
            has_password: false,
            google_subject: Some("google-subject-original"),
            google_subject_proven: false,
        };
        let identity = OidcIdentity {
            subject: "oidc-google",
            ..IDENTITY
        };
        let mut proof = VerifiedLinkProof {
            legacy_id: account.id,
            identity,
            evidence: OwnershipEvidence::GoogleSubject("google-subject-original"),
        };
        assert!(!has_link_ownership(&account, identity, Some(&proof)));
        account.google_subject_proven = true;
        assert!(has_link_ownership(&account, identity, Some(&proof)));
        proof.evidence = OwnershipEvidence::GoogleSubject("google-subject-different");
        assert!(!has_link_ownership(&account, identity, Some(&proof)));
    }
}
