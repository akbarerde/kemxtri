use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::{IntoResponse, Redirect},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::time::Duration;
use subtle::ConstantTimeEq;
use url::Url;

use super::{
    AccountState, Audit, Clock, Reply, SystemClock, Uuid, cookie, create_session, email, internal,
    json, kind_for, run, session_response, set_cookie, token,
};

pub(super) fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .max_redirects(0)
        .build()
        .into()
}

fn failure() -> Reply {
    Ok(Redirect::to("/sign-in?error=google").into_response())
}

#[derive(Deserialize)]
pub(super) struct Start {
    activate: Option<bool>,
}

pub(super) async fn start(
    State(state): State<AccountState>,
    headers: HeaderMap,
    Query(input): Query<Start>,
) -> Reply {
    let Some((client, _)) = &state.google else {
        return failure();
    };
    let site = super::site(&state, &headers)?;
    let activate = input.activate == Some(true);
    if !activate && !super::super::legacy_sessions_allowed() {
        return failure();
    }
    if activate && state.oidc.is_none() {
        return failure();
    }
    let nonce = token();
    let verifier = token();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let callback = format!("{}/api/auth/callback/google", site.origin);
    let mut url =
        Url::parse("https://accounts.google.com/o/oauth2/v2/auth").expect("Google endpoint");
    url.query_pairs_mut().extend_pairs([
        ("client_id", client.as_ref()),
        ("redirect_uri", callback.as_str()),
        ("scope", "openid email profile"),
        ("response_type", "code"),
        ("state", nonce.as_str()),
        ("code_challenge", challenge.as_str()),
        ("code_challenge_method", "S256"),
    ]);
    let mut response = Redirect::to(url.as_str()).into_response();
    set_cookie(
        site,
        &mut response,
        "kemxtri-oauth",
        &format!(
            "{nonce}.{verifier}.{}",
            if activate { "link" } else { "login" }
        ),
        300,
    );
    Ok(response)
}

#[derive(Deserialize)]
pub(super) struct Callback {
    state: Option<String>,
    code: Option<String>,
}
#[derive(Deserialize)]
struct GoogleToken {
    access_token: String,
}
#[derive(Deserialize)]
struct UserInfo {
    sub: String,
    email: String,
    email_verified: bool,
    name: Option<String>,
}

pub(super) async fn callback(
    State(state): State<AccountState>,
    headers: HeaderMap,
    Query(input): Query<Callback>,
) -> Reply {
    let Some((client, secret)) = state.google.clone() else {
        return failure();
    };
    let site = super::site(&state, &headers)?;
    let cookie_name = site.cookie_name("kemxtri-oauth");
    let Some((nonce, rest)) =
        cookie(&headers, &cookie_name).and_then(|value| value.split_once('.'))
    else {
        return failure();
    };
    let (verifier, action) = rest.split_once('.').unwrap_or((rest, "login"));
    if action != "link" && !super::super::legacy_sessions_allowed() {
        return failure();
    }
    let (Some(received), Some(code)) = (input.state, input.code) else {
        return failure();
    };
    if !bool::from(nonce.as_bytes().ct_eq(received.as_bytes())) {
        return failure();
    }
    let callback = format!("{}/api/auth/callback/google", site.origin);
    let verifier = verifier.to_owned();
    let info = tokio::task::spawn_blocking(move || -> Result<UserInfo, ureq::Error> {
        let agent = agent();
        let auth: GoogleToken = agent
            .post("https://oauth2.googleapis.com/token")
            .send_form([
                ("client_id", client.as_ref()),
                ("client_secret", secret.as_ref()),
                ("code", code.as_str()),
                ("code_verifier", verifier.as_str()),
                ("redirect_uri", callback.as_str()),
                ("grant_type", "authorization_code"),
            ])?
            .body_mut()
            .read_json()?;
        agent
            .get("https://openidconnect.googleapis.com/v1/userinfo")
            .header("Authorization", format!("Bearer {}", auth.access_token))
            .call()?
            .body_mut()
            .read_json()
    })
    .await;
    let Ok(Ok(info)) = info else {
        return failure();
    };
    let Some(email) = email(&info.email).filter(|_| info.email_verified) else {
        return failure();
    };
    if action == "link" {
        let mut response =
            super::oidc::start_web(&state, site, Some(("google", info.sub)), None).await?;
        set_cookie(site, &mut response, "kemxtri-oauth", "", 0);
        return Ok(response);
    }
    let kind = kind_for(site);
    let managed = state.oidc.is_some();
    let value = run(&state.pool, move |tx| {
        let name: String = info
            .name
            .unwrap_or_else(|| email.clone())
            .chars()
            .take(80)
            .collect();
        if !managed {
            let new_id = Uuid::now_v7().to_string();
            Audit::new(&new_id, SystemClock.now_unix_ms())
                .set_context(tx, "google_account_creation")?;
            tx.execute(
                "INSERT INTO accounts.users (id,email,name,verified,google_subject,kind,google_subject_proven)
                    VALUES ($1,$2,$3,true,$4,$5,true) ON CONFLICT DO NOTHING",
                &[&new_id, &email, &name, &info.sub, &kind],
            )?;
        }
        let row = tx.query_opt(
            "SELECT id FROM accounts.users WHERE google_subject=$1
            AND NOT disabled AND verified AND kind=$2 AND oidc_issuer IS NULL FOR UPDATE",
            &[&info.sub, &kind],
        )?;
        row.map(|row| create_session(tx, row.try_get(0)?))
            .transpose()
    })
    .await
    .map_err(internal)?;
    let Some(value) = value else {
        return failure();
    };
    let session = session_response(site, &value, json!({ "ok":true }));
    let mut response = Redirect::to("/account").into_response();
    for value in session.headers().get_all(axum::http::header::SET_COOKIE) {
        response
            .headers_mut()
            .append(axum::http::header::SET_COOKIE, value.clone());
    }
    set_cookie(site, &mut response, "kemxtri-oauth", "", 0);
    Ok(response)
}
