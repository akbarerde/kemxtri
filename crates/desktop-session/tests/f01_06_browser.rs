#![cfg(target_os = "windows")]

use std::time::Duration;

use kemxtri_desktop_session::{
    clear_session, get_session, set_session, sign_in_browser, sign_out_browser,
};
use url::Url;
use uuid::Uuid;

struct FixtureKey(String);

impl Drop for FixtureKey {
    fn drop(&mut self) {
        let _ = clear_session(&self.0);
    }
}

#[test]
#[ignore = "opens the system browser and uses disposable Windows Credential Manager entries"]
fn browser_pkce_and_credential_isolation() {
    let origin = std::env::var("KEMXTRI_F01_06_NATIVE_ORIGIN")
        .expect("point to the isolated synthetic --serve fixture");
    let url = Url::parse(&origin).expect("fixture origin must be a URL");
    assert_eq!(url.scheme(), "http");
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    assert!(url.port().is_some());
    assert_eq!(origin, url.origin().ascii_serialization());

    let api: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .max_redirects(0)
        .http_status_as_error(false)
        .build()
        .into();
    let command = |name: &str, token: &str| {
        api.post(format!("{origin}/api/v1/rpc/{name}"))
            .header("Authorization", format!("Bearer {token}"))
            .send_json(serde_json::json!({}))
            .expect("fixture RPC should respond")
            .status()
            .as_u16()
    };
    let nonce = Uuid::now_v7();
    let console = FixtureKey(format!("F01-06 Fixture Console {nonce}"));
    let studio = FixtureKey(format!("F01-06 Fixture Studio {nonce}"));
    for (app, own, other, list_users) in [
        ("console", &console, &studio, 200),
        ("studio", &studio, &console, 403),
    ] {
        let token = sign_in_browser(&origin, app).expect("complete browser PKCE on loopback");
        assert_eq!(command("whoami", &token), 200);
        assert_eq!(command("list_users", &token), list_users);

        set_session(&own.0, &origin, &token).expect("save fixture credential");
        assert!(
            get_session(&own.0, &origin)
                .unwrap()
                .is_some_and(|saved| saved == token)
        );
        assert!(get_session(&own.0, "http://127.0.0.1:1").unwrap().is_none());
        assert!(get_session(&other.0, &origin).unwrap().is_none());

        assert!(sign_out_browser(&origin, &token).expect("request fixture logout"));
        assert_eq!(command("whoami", &token), 401);
        clear_session(&own.0).expect("clear fixture credential");
        assert!(get_session(&own.0, &origin).unwrap().is_none());
    }
}
