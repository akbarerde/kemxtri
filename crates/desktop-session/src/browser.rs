use std::{
    io::{BufRead, BufReader, ErrorKind, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use url::Url;

const CALLBACK_PATH: &str = "/oauth/callback";
const BROWSER_PATH: &str = "/api/auth/oidc/native/browser";
const WAIT: Duration = Duration::from_secs(300);
static PENDING_LOGOUT: Mutex<Option<(String, Url)>> = Mutex::new(None);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Authorization {
    browser_url: String,
}

#[derive(Deserialize)]
struct Session {
    token: String,
}

/// Completes the Core authorization-code exchange from a registered loopback callback.
/// The verifier and the listener stay in the native process.
pub fn sign_in_browser(server: &str, app: &str) -> Result<String, String> {
    let server_url = server_origin(server)?;
    let server = server_url.origin().ascii_serialization();
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
        .map_err(|_| "Could not bind sign-in callback")?;
    let port = listener
        .local_addr()
        .map_err(|_| "Could not get callback address")?
        .port();
    listener
        .set_nonblocking(true)
        .map_err(|_| "Could not configure sign-in callback")?;

    let verifier = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
    let state = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>());
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let agent = http();
    let authorization: Authorization = agent
        .post(format!("{server}/api/auth/oidc/native/start"))
        .send_json(json!({ "app": app, "challenge": challenge, "state": state,
                           "redirectUri": format!("http://127.0.0.1:{port}{CALLBACK_PATH}") }))
        .and_then(|mut result| result.body_mut().with_config().limit(4096).read_json())
        .map_err(|_| "Could not start browser sign-in")?;
    let browser_url =
        Url::parse(&authorization.browser_url).map_err(|_| "Invalid browser address")?;
    if browser_url.origin() != server_url.origin()
        || browser_url.path() != BROWSER_PATH
        || !browser_url.username().is_empty()
        || browser_url.password().is_some()
        || browser_url.fragment().is_some()
    {
        return Err("Invalid browser address".into());
    }
    open::that_detached(browser_url.as_str()).map_err(|_| "Could not open the system browser")?;
    let code = wait_for_callback(listener, &state)?;
    let session: Session = agent
        .post(format!("{server}/api/auth/oidc/native/exchange"))
        .send_json(json!({ "app": app, "code": code, "verifier": verifier }))
        .and_then(|mut result| result.body_mut().with_config().limit(4096).read_json())
        .map_err(|_| "Could not complete browser sign-in")?;
    if !is_token(&session.token) {
        return Err("Invalid session response".into());
    }
    if let Ok(mut pending) = PENDING_LOGOUT.lock() {
        *pending = None;
    }
    Ok(session.token)
}

pub fn sign_out_browser(server: &str, token: &str) -> Result<bool, String> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Logout {
        logout_url: Option<String>,
    }

    let server = server_origin(server)?.origin().ascii_serialization();
    let response: Logout = http()
        .post(format!("{server}/api/auth/sign-out"))
        .header("Authorization", format!("Bearer {token}"))
        .send_empty()
        .and_then(|mut result| result.body_mut().with_config().limit(4096).read_json())
        .map_err(|_| "Could not complete browser sign-out")?;
    if let Some(value) = response.logout_url {
        let url = Url::parse(&value).map_err(|_| "Invalid sign-out address")?;
        if !allowed_http(&url)
            || !url.username().is_empty()
            || url.password().is_some()
            || url.fragment().is_some()
        {
            return Err("Invalid sign-out address".into());
        }
        *PENDING_LOGOUT
            .lock()
            .map_err(|_| "Could not retain browser sign-out")? = Some((server.clone(), url));
        return retry_browser_logout(&server);
    }
    Ok(true)
}

/// Retry only the URL issued by Core, even after the local credential has been removed.
pub fn retry_browser_logout(server: &str) -> Result<bool, String> {
    let server = server_origin(server)?.origin().ascii_serialization();
    let mut pending = PENDING_LOGOUT
        .lock()
        .map_err(|_| "Could not retry browser sign-out")?;
    let Some((_, url)) = pending
        .as_ref()
        .filter(|(origin, _)| origin.as_str() == server.as_str())
    else {
        return Ok(true);
    };
    if open::that_detached(url.as_str()).is_err() {
        return Ok(false);
    }
    *pending = None;
    Ok(true)
}

fn allowed_http(url: &Url) -> bool {
    url.scheme() == "https"
        || url.scheme() == "http" && matches!(url.host_str(), Some("localhost" | "127.0.0.1"))
}

fn server_origin(server: &str) -> Result<Url, String> {
    let server_url = Url::parse(server).map_err(|_| "Invalid server address")?;
    if !allowed_http(&server_url)
        || server_url.path() != "/"
        || server_url.query().is_some()
        || server_url.fragment().is_some()
        || !server_url.username().is_empty()
        || server_url.password().is_some()
    {
        return Err("Invalid server address".into());
    }
    Ok(server_url)
}

fn http() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .max_redirects(0)
        .build()
        .into()
}

fn wait_for_callback(listener: TcpListener, state: &str) -> Result<String, String> {
    let deadline = Instant::now() + WAIT;
    while Instant::now() < deadline {
        match listener.accept() {
            Ok((mut stream, _)) => {
                if let Some(result) = callback(&mut stream, state) {
                    return result.map_err(str::to_owned);
                }
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50))
            }
            Err(_) => return Err("Could not receive browser callback".into()),
        }
    }
    Err("Browser sign-in timed out".into())
}

fn callback(stream: &mut TcpStream, state: &str) -> Option<Result<String, &'static str>> {
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(Duration::from_secs(1))).ok()?;
    stream
        .set_write_timeout(Some(Duration::from_secs(1)))
        .ok()?;
    let mut first_line = String::new();
    BufReader::new((&mut *stream).take(2048))
        .read_line(&mut first_line)
        .ok()?;
    let result = parse_callback(&first_line, state);
    let (status, body) = if result.is_some() {
        ("200 OK", "Return to KEMXTRI to continue.")
    } else {
        (
            "400 Bad Request",
            "This sign-in request could not be recognized.",
        )
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    result
}

fn parse_callback(line: &str, expected_state: &str) -> Option<Result<String, &'static str>> {
    let mut words = line.split_ascii_whitespace();
    if words.next()? != "GET" {
        return None;
    }
    let target = words.next()?;
    if !line.ends_with('\n') || !target.starts_with("/oauth/callback?") {
        return None;
    }
    let callback = Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    let mut state = None;
    let mut code = None;
    let mut error = None;
    for (key, value) in callback.query_pairs() {
        let slot = match key.as_ref() {
            "state" => &mut state,
            "code" => &mut code,
            "error" => &mut error,
            _ => return None,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    if state?.as_ref() != expected_state {
        return None;
    }
    match (code, error) {
        (Some(code), None) if is_token(&code) => Some(Ok(code.into_owned())),
        (None, Some(error)) if error == "activation_required" => Some(Err("ACTIVATION_REQUIRED")),
        (None, Some(_)) => Some(Err("Browser sign-in failed")),
        _ => None,
    }
}

fn is_token(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loopback_accepts_only_the_expected_state_and_one_code() {
        let code = "a".repeat(43);
        let request = format!("GET /oauth/callback?state=fixture&code={code} HTTP/1.1\r\n");
        assert_eq!(parse_callback(&request, "fixture"), Some(Ok(code.clone())));
        assert_eq!(parse_callback(&request, "different"), None);
        let duplicate =
            format!("GET /oauth/callback?state=fixture&code={code}&code={code} HTTP/1.1\r\n");
        assert_eq!(parse_callback(&duplicate, "fixture"), None);
        assert_eq!(
            parse_callback(
                "GET /oauth/callback?state=fixture&error=activation_required HTTP/1.1\r\n",
                "fixture"
            ),
            Some(Err("ACTIVATION_REQUIRED"))
        );
    }
}
