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

pub(super) async fn start(State(state): State<AccountState>, headers: HeaderMap) -> Reply {
    let Some((client, _)) = &state.google else {
        return failure();
    };
    let site = super::site(&state, &headers)?;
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
        &format!("{nonce}.{verifier}"),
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
    let Some((nonce, verifier)) =
        cookie(&headers, &cookie_name).and_then(|value| value.split_once('.'))
    else {
        return failure();
    };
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
    let kind = kind_for(site);
    let value = run(&state.pool,move |tx| {
        let name: String = info.name.unwrap_or_else(|| email.clone()).chars().take(80).collect();
        // Google has verified the address, so it links to an existing account of the
        // same kind. An unverified account loses its password and pending links: whoever
        // registered it never proved they own the address.
        let linked = tx.query_opt(
            "SELECT id FROM accounts.users WHERE email=$1 AND kind=$2
             AND google_subject IS NULL FOR UPDATE",
            &[&email, &kind],
        )?;
        if let Some(row) = linked {
            let id: String = row.try_get(0)?;
            Audit::new(&id, SystemClock.now_unix_ms()).set_context(tx, "google_account_link")?;
            tx.execute(
                "UPDATE accounts.users SET google_subject=$1, verified=true,
                 password=CASE WHEN verified THEN password ELSE NULL END WHERE id=$2",
                &[&info.sub, &id],
            )?;
            tx.execute("DELETE FROM accounts.links WHERE user_id=$1", &[&id])?;
        }
        let new_id = Uuid::now_v7().to_string();
        Audit::new(&new_id, SystemClock.now_unix_ms()).set_context(tx, "google_account_creation")?;
        tx.execute("INSERT INTO accounts.users (id,email,name,verified,google_subject,kind)
            VALUES ($1,$2,$3,true,$4,$5) ON CONFLICT DO NOTHING",
            &[&new_id,&email,&name,&info.sub,&kind])?;
        let row = tx.query_opt("SELECT id FROM accounts.users WHERE google_subject=$1 AND NOT disabled AND verified AND kind=$2 FOR UPDATE",&[&info.sub,&kind])?;
        row.map(|row| create_session(tx,row.try_get(0)?)).transpose()
    }).await.map_err(internal)?;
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
