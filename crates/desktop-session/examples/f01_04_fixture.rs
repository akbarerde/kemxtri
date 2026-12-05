//! Seeds or clears a synthetic Console session in an isolated fixture profile.

use std::{env, fs};

use kemxtri_desktop_session::{clear_session, folder_tag, set_server_url, set_session};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixture {
    origin: String,
    profile: std::path::PathBuf,
    token: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = env::var_os("F01_04_SESSION_FILE").ok_or("F01_04_SESSION_FILE is required")?;
    let file = fs::canonicalize(file)?;
    let scratch = file.parent().ok_or("Missing fixture directory")?;
    if file.file_name() != Some("console-session.json".as_ref())
        || !scratch
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with("kemxtri-f01-04-"))
        || scratch.parent() != Some(fs::canonicalize(env::temp_dir())?.as_path())
    {
        return Err("Use the fixture runner's temporary session file".into());
    }
    let fixture: Fixture = serde_json::from_slice(&fs::read(&file)?)?;
    if fs::canonicalize(&fixture.profile)? != scratch.join("console")
        || !fixture
            .origin
            .strip_prefix("http://127.0.0.1:")
            .is_some_and(|port| port.parse::<u16>().is_ok())
    {
        return Err("The fixture requires a temporary Console profile and loopback API".into());
    }

    let app = format!("Console {}", folder_tag(&fixture.profile));
    match env::args().nth(1).as_deref() {
        Some("seed") => {
            set_server_url(&fixture.profile, &app, "", &fixture.origin)?;
            set_session(&app, &fixture.origin, &fixture.token)?;
        }
        Some("clear") => clear_session(&app)?,
        _ => return Err("Use seed or clear".into()),
    }
    Ok(())
}
