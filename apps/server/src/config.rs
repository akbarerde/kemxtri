use std::{env, net::IpAddr, path::PathBuf};

pub struct Config {
    pub host: IpAddr,
    pub port: u16,
    pub database_url: String,
    pub files_dir: PathBuf,
    pub public_origin: String,
    pub auth_secret: String,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let database_url = env::var("DATABASE_URL")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .ok_or("DATABASE_URL is required")?;
        let host = env::var("HOST")
            .unwrap_or_else(|_| "127.0.0.1".into())
            .parse()
            .map_err(|_| "HOST must be an IP address")?;
        let port = env::var("PORT")
            .unwrap_or_else(|_| "8080".into())
            .parse()
            .map_err(|_| "PORT must be a TCP port")?;
        let files_dir = env::var_os("FILES_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/data/files"));
        let public_origin =
            env::var("PUBLIC_ORIGIN").unwrap_or_else(|_| "http://localhost:3001".into());
        let auth_secret = env::var("BETTER_AUTH_SECRET")
            .ok()
            .filter(|value| value.len() >= 32)
            .ok_or("BETTER_AUTH_SECRET must be at least 32 characters")?;

        Ok(Self {
            host,
            port,
            database_url,
            files_dir,
            public_origin,
            auth_secret,
        })
    }
}
