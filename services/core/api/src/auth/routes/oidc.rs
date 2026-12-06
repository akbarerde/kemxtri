use std::net::SocketAddr;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use url::Url;

use super::*;
use crate::auth::{
    authenticate_app,
    oidc::{Exchange, Provider},
    policy::{OidcIdentity, SessionApp, SessionTransport},
    session_credential, store, valid_token,
};

const FLOW_SECONDS: u32 = 300;

fn flow_cookie(state_hash: &str) -> String {
    format!("kemxtri-oidc-{}", &state_hash[..24])
}

pub(super) fn web_flow_hashes(site: &Site, headers: &HeaderMap) -> Vec<String> {
    let suffix = format!("-{}", site.name);
    let prefix = if site.secure {
        "__Host-kemxtri-oidc-"
    } else {
        "kemxtri-oidc-"
    };
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|value| value.trim().split_once('='))
        .filter(|(name, value)| {
            name.strip_prefix(prefix)
                .and_then(|name| name.strip_suffix(suffix.as_str()))
                .is_some_and(|hash| {
                    hash.len() == 24 && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
                && valid_token(value)
        })
        .map(|(_, value)| digest(value))
        .collect()
}

pub(super) fn web_app(site: &Site) -> SessionApp {
    match site.name {
        "organizer" => SessionApp::Organizer,
        "team" => SessionApp::Team,
        _ => SessionApp::Main,
    }
}

fn provider(state: &AccountState, site: &Site) -> Result<Arc<Provider>, Error> {
    state
        .oidc
        .as_ref()
        .filter(|_| site.secure || site.is_local())
        .cloned()
        .ok_or_else(|| error(StatusCode::SERVICE_UNAVAILABLE, "OIDC_UNAVAILABLE"))
}

/// Where to send the person after sign-in. Anything that is not a plain path on
/// this site is dropped, so the default landing page applies.
#[derive(Deserialize, Default)]
pub(super) struct Landing {
    next: Option<String>,
}

pub(super) fn safe_next(value: &str) -> Option<String> {
    let allowed = value.len() <= 512
        && value.starts_with('/')
        && !value.starts_with("//")
        && !value.starts_with("/api/")
        && value != "/api"
        && value
            .bytes()
            .all(|byte| (0x21..=0x7e).contains(&byte) && byte != b'\\');
    allowed.then(|| value.to_owned())
}

pub(super) async fn start(
    State(state): State<AccountState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(landing): Query<Landing>,
) -> Reply {
    let site = site(&state, &headers)?;
    provider(&state, site)?;
    limit(&state, peer, &headers).await?;
    let next = landing.next.as_deref().and_then(safe_next);
    start_web(&state, site, None, next).await
}

#[derive(Deserialize)]
#[serde(tag = "method", rename_all = "snake_case")]
pub(super) enum Activation {
    Password { email: String, password: String },
    Recovery { code: String },
}

pub(super) async fn activate(
    State(state): State<AccountState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Query(landing): Query<Landing>,
    Json(input): Json<Activation>,
) -> Reply {
    let site = allowed(&state, &headers)?;
    if headers.get(header::ORIGIN).is_none() {
        return Err(error(StatusCode::FORBIDDEN, "INVALID_ORIGIN"));
    }
    provider(&state, site)?;
    limit(&state, peer, &headers).await?;
    let evidence = match input {
        Activation::Password {
            email: address,
            password,
        } => {
            let email = email(&address).ok_or_else(invalid)?;
            if password.chars().count() > 128 {
                return Err(invalid());
            }
            let permit = hashing(&state).await?;
            let id = run(&state.pool, move |tx| {
                let _permit = permit;
                let row = tx.query_opt(
                    "SELECT id,password FROM accounts.users WHERE email=$1 AND verified AND NOT disabled
                      AND oidc_issuer IS NULL AND NOT legacy_password_recovery_required",
                    &[&email],
                )?;
                let stored: Option<String> = row.as_ref().map(|row| row.try_get("password")).transpose()?.flatten();
                if !password_matches(&password, stored.as_deref()) {
                    return Ok(None);
                }
                row.map(|row| row.try_get::<_, String>("id")).transpose().map_err(Into::into)
            }).await.map_err(internal)?;
            (
                "password",
                id.ok_or_else(|| error(StatusCode::UNAUTHORIZED, "ACTIVATION_PROOF_REQUIRED"))?,
            )
        }
        Activation::Recovery { code } if valid_token(&code) => ("recovery", digest(&code)),
        Activation::Recovery { .. } => return Err(invalid()),
    };
    // The client navigates explicitly following the same-origin POST.
    let next = landing.next.as_deref().and_then(safe_next);
    web_authorization(&state, site, Some(evidence), true, next).await
}

pub(super) async fn start_web(
    state: &AccountState,
    site: &Site,
    evidence: Option<(&'static str, String)>,
    next: Option<String>,
) -> Reply {
    web_authorization(state, site, evidence, false, next).await
}

async fn web_authorization(
    state: &AccountState,
    site: &Site,
    evidence: Option<(&'static str, String)>,
    json_reply: bool,
    next: Option<String>,
) -> Reply {
    let app = web_app(site);
    let provider = provider(state, site)?;
    let origin = site.origin.clone();
    let state_token = token();
    let secret = token();
    let state_hash = digest(&state_token);
    let cookie_name = flow_cookie(&state_hash);
    let browser_hash = digest(&secret);
    let origin_for_provider = origin.clone();
    let auth = tokio::task::spawn_blocking(move || {
        provider.authorize(app, &origin_for_provider, state_token)
    })
    .await
    .map_err(internal)?
    .ok_or_else(provider_failed)?;
    let url = auth.url;
    let (evidence_kind, evidence_value) = evidence.unzip();
    run(&state.pool, move |tx| {
        tx.execute("INSERT INTO accounts.oidc_flows
                   (state_hash,browser_hash,application,origin,nonce,provider_verifier,evidence_kind,evidence_value,next_path,expires_at)
                   VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,now()+interval '5 minutes')",
                   &[&state_hash,&browser_hash,&app.as_str(),&origin,&auth.nonce,&auth.verifier,&evidence_kind,&evidence_value,&next])?;
        Ok(())
    }).await.map_err(internal)?;
    let mut response = if json_reply {
        Json(json!({ "authorizationUrl": url.as_str() })).into_response()
    } else {
        Redirect::to(url.as_str()).into_response()
    };
    set_cookie(site, &mut response, &cookie_name, &secret, FLOW_SECONDS);
    Ok(response)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct NativeStart {
    app: String,
    challenge: String,
    redirect_uri: String,
    state: String,
}

pub(super) async fn native_start(
    State(state): State<AccountState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Json(input): Json<NativeStart>,
) -> Reply {
    let site = allowed(&state, &headers)?;
    let app = native_app(&input.app)?;
    provider(&state, site)?;
    limit(&state, peer, &headers).await?;
    if !valid_token(&input.challenge)
        || !valid_token(&input.state)
        || loopback(&input.redirect_uri).is_none()
    {
        return Err(invalid());
    }
    let flow = token();
    let hash = digest(&flow);
    let origin = site.origin.clone();
    run(&state.pool, move |tx| {
        tx.execute("INSERT INTO accounts.oidc_flows
                   (state_hash,application,origin,nonce,provider_verifier,native_redirect,native_challenge,native_state,expires_at)
                   VALUES ($1,$2,$3,'','',$4,$5,$6,now()+interval '5 minutes')",
                   &[&hash,&app.as_str(),&origin,&input.redirect_uri,&input.challenge,&input.state])?;
        Ok(())
    }).await.map_err(internal)?;
    Ok(Json(json!({ "browserUrl": format!("{}/api/auth/oidc/native/browser?state={flow}", site.origin) })).into_response())
}

#[derive(Deserialize)]
pub(super) struct Browser {
    state: String,
}

pub(super) async fn native_browser(
    State(state): State<AccountState>,
    headers: HeaderMap,
    Query(input): Query<Browser>,
) -> Reply {
    let site = site(&state, &headers)?;
    if !valid_token(&input.state) {
        return Err(invalid());
    }
    let hash = digest(&input.state);
    let cookie_name = flow_cookie(&hash);
    let origin = site.origin.clone();
    let secret = token();
    let browser_hash = digest(&secret);
    let app = run(&state.pool, {
        let hash = hash.clone();
        let origin = origin.clone();
        move |tx| {
            let row = tx.query_opt(
                "UPDATE accounts.oidc_flows SET browser_hash=$3 WHERE state_hash=$1 AND origin=$2
                  AND native_redirect IS NOT NULL AND browser_hash IS NULL AND expires_at>now()
                  RETURNING application",
                &[&hash, &origin, &browser_hash],
            )?;
            let name: Option<String> = row.map(|row| row.try_get(0)).transpose()?;
            Ok(name.as_deref().and_then(|name| native_app(name).ok()))
        }
    })
    .await
    .map_err(internal)?
    .ok_or_else(failed_flow)?;
    let provider = provider(&state, site)?;
    let origin_for_provider = origin.clone();
    let auth = tokio::task::spawn_blocking(move || {
        provider.authorize(app, &origin_for_provider, input.state)
    })
    .await
    .map_err(internal)?
    .ok_or_else(provider_failed)?;
    let url = auth.url;
    run(&state.pool, move |tx| {
        tx.execute(
            "UPDATE accounts.oidc_flows SET nonce=$3,provider_verifier=$4
                    WHERE state_hash=$1 AND origin=$2",
            &[&hash, &origin, &auth.nonce, &auth.verifier],
        )?;
        Ok(())
    })
    .await
    .map_err(internal)?;
    let mut response = Redirect::to(url.as_str()).into_response();
    set_cookie(site, &mut response, &cookie_name, &secret, FLOW_SECONDS);
    Ok(response)
}

#[derive(Deserialize)]
pub(super) struct Callback {
    state: String,
    code: Option<String>,
}

pub(super) async fn callback(
    State(state): State<AccountState>,
    headers: HeaderMap,
    Query(input): Query<Callback>,
) -> Reply {
    let site = site(&state, &headers)?;
    if !valid_token(&input.state) {
        return Err(invalid());
    }
    let state_hash = digest(&input.state);
    let cookie_name = flow_cookie(&state_hash);
    // The provider sends a person here, so an expired or repeated flow returns
    // to sign-in. Cookies stay: a sign-out must still find a flow in progress.
    let expired = || Ok(sign_in_redirect(site, "expired", None));
    let Some(browser) =
        cookie(&headers, &site.cookie_name(&cookie_name)).filter(|value| valid_token(value))
    else {
        return expired();
    };
    let browser_hash = digest(browser);
    let origin = site.origin.clone();
    let flow = state_hash.clone();
    let row = run(&state.pool, move |tx| {
        Ok(tx.query_opt(
            "UPDATE accounts.oidc_flows SET claimed=true
           WHERE state_hash=$1 AND origin=$2 AND browser_hash=$3 AND expires_at>now() AND NOT claimed
           RETURNING application,nonce,provider_verifier,evidence_kind,evidence_value,
                     native_redirect,native_challenge,native_state,started_at,next_path",
            &[&flow, &origin, &browser_hash],
        )?)
    })
    .await
    .map_err(internal)?;
    let Some(row) = row else {
        return expired();
    };
    let read = |name| row.try_get::<_, Option<String>>(name).map_err(internal);
    let app = SessionApp::from_name(row.try_get("application").map_err(internal)?)
        .ok_or_else(failed_flow)?;
    let native = read("native_redirect")?
        .zip(read("native_challenge")?)
        .zip(read("native_state")?);
    let next = read("next_path")?.and_then(|value| safe_next(&value));
    let fail = |error| {
        callback_result(
            site,
            &cookie_name,
            native.as_ref().map(|((url, _), state)| (url, state)),
            Err(error),
            next.as_deref(),
        )
    };
    let Some(code) = input
        .code
        .filter(|code| !code.is_empty() && code.len() < 2048)
    else {
        return fail("provider");
    };
    let nonce: String = row.try_get("nonce").map_err(internal)?;
    let verifier: String = row.try_get("provider_verifier").map_err(internal)?;
    let started_at = row.try_get(8).map_err(internal)?;
    let provider = provider(&state, site)?;
    let origin = site.origin.clone();
    let verified = tokio::task::spawn_blocking(move || {
        provider.exchange(Exchange {
            app,
            origin: &origin,
            code: &code,
            verifier: &verifier,
            nonce: &nonce,
            started_at,
        })
    })
    .await
    .map_err(internal)?;
    let Some(verified) = verified else {
        return fail("provider");
    };
    if let Some(adapter) = state.identity.clone() {
        // Best effort. Without the adapter's answer the session simply has no MFA proof.
        let (issuer, subject, authenticated_at, claims) = verified.evidence_inputs();
        let _ = crate::access::provider::attest_login(
            &state.pool,
            adapter,
            issuer,
            subject,
            authenticated_at,
            claims,
        )
        .await;
    }
    let evidence = read("evidence_kind")?.zip(read("evidence_value")?);
    let challenge = native.as_ref().map(|((_, challenge), _)| challenge.clone());
    let origin = site.origin.clone();
    let session = run(&state.pool, move |tx| {
        // The provider exchange runs outside the transaction. Logout can cancel
        // this browser flow until the credential is atomically attached below.
        if tx.query_opt("SELECT 1 FROM accounts.oidc_flows WHERE state_hash=$1 AND expires_at>now() FOR UPDATE",
                        &[&state_hash])?.is_none() {
            return Ok(None);
        }
        let login = verified.as_login();
        let evidence = evidence
            .as_ref()
            .and_then(|(kind, value)| match kind.as_str() {
                "password" => Some(store::LinkEvidence::Password(value)),
                "google" => Some(store::LinkEvidence::Google(value)),
                "recovery" => Some(store::LinkEvidence::Recovery(value)),
                _ => None,
            });
        let Some(user_id) = store::login(tx, &login, app, evidence)? else {
            return Ok(None);
        };
        if let Some(challenge) = challenge {
            let handoff = token();
            tx.execute(
                "INSERT INTO accounts.oidc_handoffs
                        (code_hash,user_id,application,origin,challenge,authenticated_at,expires_at)
                        VALUES ($1,$2,$3,$4,$5,$6,now()+interval '1 minute')",
                &[
                    &digest(&handoff),
                    &user_id,
                    &app.as_str(),
                    &origin,
                    &challenge,
                    &login.authenticated_at,
                ],
            )?;
            Ok(Some(Completion::Credential(handoff)))
        } else {
            let return_to_desktop = app == SessionApp::Organizer
                && tx
                    .query_one(
                        "SELECT kind='internal' FROM accounts.users WHERE id=$1",
                        &[&user_id],
                    )?
                    .try_get::<_, bool>(0)?;
            if return_to_desktop {
                return Ok(Some(Completion::DesktopReady));
            }
            let session = store::create_session(tx, &user_id, app, login.authenticated_at)?;
            tx.execute(
                "UPDATE accounts.oidc_flows SET web_session_hash=$2 WHERE state_hash=$1",
                &[&state_hash, &digest(&session)],
            )?;
            Ok(Some(Completion::Credential(session)))
        }
    })
    .await
    .map_err(internal)?;
    callback_result(
        site,
        &cookie_name,
        native.as_ref().map(|((url, _), state)| (url, state)),
        session.as_ref().ok_or("activation_required"),
        next.as_deref(),
    )
}

enum Completion {
    Credential(String),
    DesktopReady,
}

fn callback_result(
    site: &Site,
    cookie_name: &str,
    native: Option<(&String, &String)>,
    result: Result<&Completion, &str>,
    next: Option<&str>,
) -> Reply {
    let mut response = if let Some((redirect, state)) = native {
        let mut url = loopback(redirect).ok_or_else(failed_flow)?;
        let (key, value) = match result {
            Ok(Completion::Credential(code)) => ("code", code.as_str()),
            Ok(Completion::DesktopReady) => return Err(failed_flow()),
            Err(reason) => ("error", reason),
        };
        url.query_pairs_mut()
            .append_pair("state", state)
            .append_pair(key, value);
        Redirect::to(url.as_str()).into_response()
    } else {
        match result {
            Ok(Completion::DesktopReady) => {
                Redirect::to("/sign-in?oidcDesktop=ready").into_response()
            }
            Ok(Completion::Credential(value)) => {
                let path = next.unwrap_or(if site.name == "organizer" {
                    "/account"
                } else {
                    "/"
                });
                let mut response = Redirect::to(path).into_response();
                set_cookie(
                    site,
                    &mut response,
                    "kemxtri",
                    value,
                    web_app(site).profile().absolute_lifetime.as_secs() as u32,
                );
                response
            }
            Err(reason) => sign_in_redirect(site, reason, next),
        }
    };
    set_cookie(site, &mut response, cookie_name, "", 0);
    Ok(response)
}

/// Back to sign-in with the reason. Organizer keeps the person's destination, so
/// the next attempt still ends where they were headed.
fn sign_in_redirect(site: &Site, reason: &str, next: Option<&str>) -> Response {
    let organizer = site.name == "organizer";
    let path = if organizer { "/sign-in" } else { "/" };
    let mut url = format!("{path}?oidcError={reason}");
    if let Some(next) = next.filter(|_| organizer) {
        url.push_str("&next=");
        url.extend(url::form_urlencoded::byte_serialize(next.as_bytes()));
    }
    Redirect::to(&url).into_response()
}

#[derive(Deserialize)]
pub(super) struct NativeExchange {
    app: String,
    code: String,
    verifier: String,
}

pub(super) async fn native_exchange(
    State(state): State<AccountState>,
    headers: HeaderMap,
    Json(input): Json<NativeExchange>,
) -> Reply {
    let site = allowed(&state, &headers)?;
    let app = native_app(&input.app)?;
    provider(&state, site)?;
    if !valid_token(&input.code) || !valid_token(&input.verifier) {
        return Err(invalid());
    }
    let hash = digest(&input.code);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(input.verifier.as_bytes()));
    let origin = site.origin.clone();
    let session = run(&state.pool, move |tx| {
        let row = tx.query_opt("SELECT u.id FROM accounts.oidc_handoffs h JOIN accounts.users u ON h.user_id=u.id
                      WHERE h.code_hash=$1 AND h.application=$2 AND h.origin=$3 AND h.challenge=$4 AND h.expires_at>now()
                            AND NOT u.disabled AND u.verified FOR UPDATE OF u",
                      &[&hash,&app.as_str(),&origin,&challenge])?;
        let Some(row) = row else { return Ok(None); };
        let id: String = row.try_get(0)?;
        let consumed = tx.query_opt("DELETE FROM accounts.oidc_handoffs WHERE code_hash=$1 AND expires_at>now() RETURNING authenticated_at", &[&hash])?;
        consumed.map(|row| store::create_session(tx, &id, app, row.try_get(0)?)).transpose()
    }).await.map_err(internal)?.ok_or_else(failed_flow)?;
    Ok(Json(json!({ "token": session })).into_response())
}

#[derive(Deserialize)]
pub(super) struct Activity {
    app: Option<String>,
}

pub(super) async fn activity(
    State(state): State<AccountState>,
    headers: HeaderMap,
    Json(input): Json<Activity>,
) -> Reply {
    let site = allowed(&state, &headers)?;
    let (app, cookie_name) = if headers.contains_key(header::AUTHORIZATION) {
        (
            native_app(input.app.as_deref().ok_or_else(invalid)?)?,
            String::new(),
        )
    } else {
        (web_app(site), site.cookie_name("kemxtri"))
    };
    let (hash, transport) =
        session_credential(&headers, &cookie_name).map_err(|_| failed_flow())?;
    if transport != app.profile().transport {
        return Err(failed_flow());
    }
    let current = run(&state.pool, move |tx| {
        tx.query_opt("SELECT token_hash FROM accounts.sessions WHERE token_hash=$1 FOR UPDATE", &[&hash])?;
        match authenticate_app(tx, &headers, &cookie_name, Some(app)) {
            Ok(_) => {},
            Err(CommandError::Unauthorized { .. } | CommandError::Forbidden { .. }) => return Ok(false),
            Err(error) => return Err(error),
        }
        tx.execute("UPDATE accounts.sessions SET last_activity_at=GREATEST(last_activity_at,clock_timestamp())
                    WHERE token_hash=$1 AND application=$2", &[&hash,&app.as_str()])?;
        Ok(true)
    }).await.map_err(internal)?;
    if !current {
        return Err(failed_flow());
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Revocation {
    issuer: String,
    subject: String,
    event_id: String,
}

pub(super) async fn revoke(
    State(state): State<AccountState>,
    headers: HeaderMap,
    Json(input): Json<Revocation>,
) -> Reply {
    let provider = state.oidc.as_ref().ok_or_else(failed_flow)?;
    let secret = provider.revocation_secret.as_str();
    let presented = headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.strip_prefix("Bearer "))
        .ok_or_else(failed_flow)?;
    if !bool::from(
        digest(presented)
            .as_bytes()
            .ct_eq(digest(secret).as_bytes()),
    ) {
        return Err(failed_flow());
    }
    if input.issuer != provider.issuer()
        || input.subject.is_empty()
        || input.subject.len() > 255
        || input.event_id.is_empty()
        || input.event_id.len() > 255
    {
        return Err(invalid());
    }
    run(&state.pool, move |tx| {
        store::revoke_identity(
            tx,
            OidcIdentity {
                issuer: &input.issuer,
                subject: &input.subject,
            },
            &input.event_id,
        )
    })
    .await
    .map_err(internal)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn native_app(name: &str) -> Result<SessionApp, Error> {
    SessionApp::from_name(name)
        .filter(|app| app.profile().transport == SessionTransport::Bearer)
        .ok_or_else(invalid)
}

fn loopback(input: &str) -> Option<Url> {
    let url = Url::parse(input).ok()?;
    let port = url.port()?;
    (input == format!("http://127.0.0.1:{port}/oauth/callback") && port > 1024).then_some(url)
}

fn provider_failed() -> Error {
    error(StatusCode::BAD_GATEWAY, "OIDC_PROVIDER_FAILED")
}
fn failed_flow() -> Error {
    error(StatusCode::UNAUTHORIZED, "OIDC_FLOW_INVALID")
}

#[cfg(test)]
mod tests {
    use super::safe_next;

    #[test]
    fn next_is_a_plain_path_on_this_site() {
        for ok in ["/account", "/account?tab=1#top", "/onboarding/abc", "/"] {
            assert_eq!(safe_next(ok).as_deref(), Some(ok), "{ok}");
        }
        let long = format!("/{}", "a".repeat(512));
        let bad = [
            "",
            "account",
            "//evil.example",
            "/\\evil.example",
            "/a\\b",
            "https://evil.example",
            "/api/auth/sign-out",
            "/api",
            "/a b",
            "/a\nb",
            "/a\u{7f}",
            "/caf\u{e9}",
            long.as_str(),
        ];
        for value in bad {
            assert_eq!(safe_next(value), None, "{value:?}");
        }
    }
}
