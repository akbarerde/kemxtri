use std::{env, net::IpAddr, path::PathBuf};

pub struct Config {
    pub host: IpAddr,
    pub port: u16,
    pub database_url: String,
    pub data_dir: PathBuf,
    pub files_dir: PathBuf,
    pub frontend_dir: PathBuf,
    pub public_origin: String,
    pub trust_proxy: bool,
}

pub fn optional(key: &str) -> Option<String> {
    env::var(key).ok().filter(|value| !value.trim().is_empty())
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        let database_url = optional("DATABASE_URL").ok_or("DATABASE_URL is required")?;
        let host = optional("HOST")
            .unwrap_or_else(|| "127.0.0.1".into())
            .parse()
            .map_err(|_| "HOST must be an IP address")?;
        let port = optional("PORT")
            .unwrap_or_else(|| "8080".into())
            .parse()
            .map_err(|_| "PORT must be a TCP port")?;
        let data_dir =
            PathBuf::from(optional("PORTAL_DATA_DIR").ok_or("PORTAL_DATA_DIR is required")?);
        let files_dir = env::var_os("FILES_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| data_dir.join("files"));
        let frontend_dir = env::var_os("FRONTEND_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dist"));
        let origin = optional("PORTAL_ORIGIN")
            .or_else(|| optional("PUBLIC_ORIGIN"))
            .unwrap_or_else(|| "http://localhost:3001".into());
        let url = url::Url::parse(&origin).map_err(|_| "PORTAL_ORIGIN must be an HTTP origin")?;
        let public_origin = url.origin().ascii_serialization();
        if !matches!(url.scheme(), "https" | "http")
            || origin.trim_end_matches('/') != public_origin
        {
            return Err("PORTAL_ORIGIN must be an HTTP origin".into());
        }
        let trust_proxy = optional("TRUST_PORTAL_PROXY").as_deref() == Some("true");
        Ok(Self {
            host,
            port,
            database_url,
            data_dir,
            files_dir,
            frontend_dir,
            public_origin,
            trust_proxy,
        })
    }
}
