use std::time::{Duration, SystemTime};

use openidconnect::{
    AccessTokenHash, AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointMaybeSet,
    EndpointNotSet, EndpointSet, IssuerUrl, Nonce, OAuth2TokenResponse, PkceCodeChallenge,
    PkceCodeVerifier, RedirectUrl, Scope, TokenResponse,
    core::{
        CoreAuthPrompt, CoreAuthenticationFlow, CoreClient, CoreProviderMetadata,
        CoreUserInfoClaims,
    },
    http::{Request, Response},
};
use url::Url;

use crate::access::provider::LoginClaims;
use crate::config::optional;

use super::policy::{OidcIdentity, SessionApp};
use super::store::IdentityLogin;

type Client = CoreClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

pub(super) const CALLBACK: &str = "/api/auth/oidc/callback";

#[derive(Clone)]
pub(super) struct Provider {
    issuer: IssuerUrl,
    web_id: ClientId,
    web_secret: ClientSecret,
    console_id: ClientId,
    studio_id: ClientId,
    trusted_audiences: Vec<String>,
    logout: Option<Url>,
    pub(super) revocation_secret: String,
    allow_local_http: bool,
}

pub(super) struct Authorization {
    pub(super) url: Url,
    pub(super) verifier: String,
    pub(super) nonce: String,
}

pub(super) struct VerifiedLogin {
    issuer: String,
    subject: String,
    email: Option<String>,
    name: Option<String>,
    authenticated_at: SystemTime,
    started_at: SystemTime,
    amr: Vec<String>,
    acr: Option<String>,
}

impl VerifiedLogin {
    /// The identity and token claims the provider adapter is asked about.
    pub(super) fn evidence_inputs(&self) -> (String, String, SystemTime, LoginClaims) {
        (
            self.issuer.clone(),
            self.subject.clone(),
            self.authenticated_at,
            LoginClaims {
                amr: self.amr.clone(),
                acr: self.acr.clone(),
            },
        )
    }

    pub(super) fn as_login(&self) -> IdentityLogin<'_> {
        IdentityLogin {
            identity: OidcIdentity {
                issuer: &self.issuer,
                subject: &self.subject,
            },
            verified_email: self.email.as_deref(),
            name: self.name.as_deref(),
            authenticated_at: self.authenticated_at,
            started_at: self.started_at,
        }
    }
}

impl Provider {
    pub(super) fn from_env() -> Result<Option<Self>, String> {
        // Anything else would silently mean "no transition".
        if optional("OIDC_ALLOW_LEGACY_SESSIONS").is_some_and(|value| value != "true") {
            return Err("OIDC_ALLOW_LEGACY_SESSIONS must be true or empty".into());
        }
        let issuer = optional("OIDC_ISSUER");
        if issuer.is_none()
            && ![
                "OIDC_WEB_CLIENT_ID",
                "OIDC_WEB_CLIENT_SECRET",
                "OIDC_CONSOLE_CLIENT_ID",
                "OIDC_STUDIO_CLIENT_ID",
                "OIDC_TRUSTED_AUDIENCES",
                "OIDC_END_SESSION_URL",
                "OIDC_REVOCATION_SECRET",
                "OIDC_ALLOW_LOOPBACK_HTTP",
                "OIDC_ALLOW_LEGACY_SESSIONS",
            ]
            .into_iter()
            .any(|key| optional(key).is_some())
        {
            return Ok(None);
        }
        let required = |key| optional(key).ok_or_else(|| format!("{key} is required for OIDC"));
        let issuer = IssuerUrl::new(issuer.ok_or("OIDC_ISSUER is required for OIDC")?)
            .map_err(|_| "Invalid OIDC_ISSUER")?;
        let allow_local_http = optional("OIDC_ALLOW_LOOPBACK_HTTP").as_deref() == Some("true");
        if !endpoint_allowed(issuer.url(), allow_local_http) || issuer.url().query().is_some() {
            return Err("Invalid OIDC_ISSUER".into());
        }
        let logout = optional("OIDC_END_SESSION_URL")
            .map(|value| {
                Url::parse(&value)
                    .ok()
                    .filter(|url| endpoint_allowed(url, allow_local_http))
                    .ok_or("Invalid OIDC_END_SESSION_URL")
            })
            .transpose()?;
        let web_id = ClientId::new(required("OIDC_WEB_CLIENT_ID")?);
        let web_secret = ClientSecret::new(required("OIDC_WEB_CLIENT_SECRET")?);
        let console_id = ClientId::new(required("OIDC_CONSOLE_CLIENT_ID")?);
        let studio_id = ClientId::new(required("OIDC_STUDIO_CLIENT_ID")?);
        if console_id == web_id || studio_id == web_id || console_id == studio_id {
            return Err("OIDC client IDs must be distinct".into());
        }
        let revocation_secret = required("OIDC_REVOCATION_SECRET")?;
        if revocation_secret.len() < 32
            || !revocation_secret
                .bytes()
                .all(|byte| byte.is_ascii_graphic())
        {
            return Err("Invalid OIDC_REVOCATION_SECRET".into());
        }
        Ok(Some(Self {
            issuer,
            web_id,
            web_secret,
            console_id,
            studio_id,
            trusted_audiences: optional("OIDC_TRUSTED_AUDIENCES")
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_owned)
                .collect(),
            logout,
            revocation_secret,
            allow_local_http,
        }))
    }

    pub(super) fn issuer(&self) -> &str {
        self.issuer.as_str()
    }

    fn client_id(&self, app: SessionApp) -> &ClientId {
        match app {
            SessionApp::Console => &self.console_id,
            SessionApp::Studio => &self.studio_id,
            _ => &self.web_id,
        }
    }

    fn http(&self) -> impl Fn(Request<Vec<u8>>) -> Result<Response<Vec<u8>>, ureq::Error> + use<> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .https_only(!self.allow_local_http)
            .timeout_global(Some(Duration::from_secs(10)))
            .max_redirects(0)
            .http_status_as_error(false)
            .build()
            .into();
        let allow_local_http = self.allow_local_http;
        move |request| {
            if !Url::parse(&request.uri().to_string())
                .is_ok_and(|url| endpoint_allowed(&url, allow_local_http))
            {
                return Err(ureq::Error::Io(std::io::Error::other(
                    "Invalid OIDC endpoint",
                )));
            }
            let (parts, mut body) = agent.run(request)?.into_parts();
            Ok(Response::from_parts(
                parts,
                body.with_config().limit(262_144).read_to_vec()?,
            ))
        }
    }

    fn client(
        &self,
        app: SessionApp,
        origin: &str,
        http: &impl openidconnect::SyncHttpClient,
    ) -> Option<Client> {
        let metadata = CoreProviderMetadata::discover(&self.issuer, http).ok()?;
        if !endpoint_allowed(
            metadata.authorization_endpoint().url(),
            self.allow_local_http,
        ) {
            return None;
        }
        let secret = (!matches!(app, SessionApp::Console | SessionApp::Studio))
            .then(|| self.web_secret.clone());
        Some(
            CoreClient::from_provider_metadata(metadata, self.client_id(app).clone(), secret)
                .set_redirect_uri(RedirectUrl::new(format!("{origin}{CALLBACK}")).ok()?),
        )
    }

    pub(super) fn authorize(
        &self,
        app: SessionApp,
        origin: &str,
        state: String,
    ) -> Option<Authorization> {
        let client = self.client(app, origin, &self.http())?;
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let (url, _, nonce) = client
            .authorize_url(
                CoreAuthenticationFlow::AuthorizationCode,
                move || CsrfToken::new(state),
                Nonce::new_random,
            )
            .add_scope(Scope::new("email".into()))
            .add_scope(Scope::new("profile".into()))
            .add_prompt(CoreAuthPrompt::Login)
            .set_max_age(Duration::ZERO)
            .set_pkce_challenge(challenge)
            .url();
        Some(Authorization {
            url,
            verifier: verifier.secret().to_owned(),
            nonce: nonce.secret().to_owned(),
        })
    }

    pub(super) fn exchange(&self, flow: Exchange<'_>) -> Option<VerifiedLogin> {
        let http = self.http();
        let client = self.client(flow.app, flow.origin, &http)?;
        let tokens = client
            .exchange_code(AuthorizationCode::new(flow.code.to_owned()))
            .ok()?
            .set_pkce_verifier(PkceCodeVerifier::new(flow.verifier.to_owned()))
            .request(&http)
            .ok()?;
        let verifier = client
            .id_token_verifier()
            .set_other_audience_verifier_fn(|audience| {
                self.trusted_audiences
                    .iter()
                    .any(|trusted| trusted == audience.as_str())
            });
        let id_token = tokens.id_token()?;
        let claims = id_token
            .claims(&verifier, &Nonce::new(flow.nonce.to_owned()))
            .ok()?;
        if claims.authorized_party().map_or_else(
            || claims.audiences().len() != 1,
            |azp| azp != self.client_id(flow.app),
        ) {
            return None;
        }
        if let Some(expected) = claims.access_token_hash() {
            let actual = AccessTokenHash::from_token(
                tokens.access_token(),
                id_token.signing_alg().ok()?,
                id_token.signing_key(&verifier).ok()?,
            )
            .ok()?;
            if &actual != expected {
                return None;
            }
        }
        let authenticated_at = SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(
            claims.auth_time()?.timestamp().try_into().ok()?,
        ))?;
        let now = SystemTime::now();
        if authenticated_at + Duration::from_secs(60) < flow.started_at
            || authenticated_at > now + Duration::from_secs(60)
        {
            return None;
        }
        let (email, name) = if claims.email_verified() == Some(true) && claims.email().is_some() {
            (
                claims.email().map(|email| email.as_str().to_owned()),
                claims
                    .name()
                    .and_then(|name| name.get(None))
                    .map(|name| name.as_str().to_owned()),
            )
        } else {
            let info: CoreUserInfoClaims = client
                .user_info(
                    tokens.access_token().to_owned(),
                    Some(claims.subject().clone()),
                )
                .ok()?
                .request(&http)
                .ok()?;
            (
                (info.email_verified() == Some(true))
                    .then(|| info.email().map(|email| email.as_str().to_owned()))
                    .flatten(),
                info.name()
                    .and_then(|name| name.get(None))
                    .map(|name| name.as_str().to_owned()),
            )
        };
        Some(VerifiedLogin {
            issuer: self.issuer.as_str().to_owned(),
            subject: claims.subject().as_str().to_owned(),
            email: Some(email?),
            name,
            authenticated_at: authenticated_at.min(now),
            started_at: flow.started_at,
            amr: claims
                .auth_method_refs()
                .map(|methods| {
                    methods
                        .iter()
                        .map(|method| method.as_str().to_owned())
                        .collect()
                })
                .unwrap_or_default(),
            acr: claims
                .auth_context_ref()
                .map(|class| class.as_str().to_owned()),
        })
    }

    pub(super) fn logout_url(&self, app: SessionApp, origin: &str) -> Option<Url> {
        let mut url = self.logout.clone()?;
        url.query_pairs_mut()
            .append_pair("client_id", self.client_id(app).as_str())
            .append_pair("post_logout_redirect_uri", &format!("{origin}/"));
        Some(url)
    }
}

pub(super) struct Exchange<'a> {
    pub(super) app: SessionApp,
    pub(super) origin: &'a str,
    pub(super) code: &'a str,
    pub(super) verifier: &'a str,
    pub(super) nonce: &'a str,
    pub(super) started_at: SystemTime,
}

fn endpoint_allowed(url: &Url, local: bool) -> bool {
    (url.scheme() == "https"
        || local && url.scheme() == "http" && url.host_str() == Some("127.0.0.1"))
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
}
