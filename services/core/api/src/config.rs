use std::{env, net::IpAddr, path::PathBuf};

use axum::http::{HeaderMap, header};

/// One public web application served by this process.
#[derive(Clone, Debug)]
pub struct Site {
    /// Short name used in cookie names, e.g. `organizer`.
    pub name: &'static str,
    /// Origin without a path, e.g. `https://organizer.example.com`.
    pub origin: String,
    /// `Host` header value of the origin (host plus a non-default port).
    pub host: String,
    pub secure: bool,
    pub dir: PathBuf,
}

impl Site {
    fn new(name: &'static str, origin: &str, dir: PathBuf) -> Result<Self, String> {
        let url = url::Url::parse(origin)
            .map_err(|_| format!("{} must be an HTTP origin", Self::variable(name)))?;
        let canonical = url.origin().ascii_serialization();
        if !matches!(url.scheme(), "https" | "http") || origin.trim_end_matches('/') != canonical {
            return Err(format!("{} must be an HTTP origin", Self::variable(name)));
        }
        let host = url
            .port()
            .map_or_else(
                || url.host_str().map(str::to_owned),
                |port| url.host_str().map(|host| format!("{host}:{port}")),
            )
            .ok_or_else(|| format!("{} must be an HTTP origin", Self::variable(name)))?;
        Ok(Self {
            name,
            secure: url.scheme() == "https",
            origin: canonical,
            host,
            dir,
        })
    }

    fn variable(name: &str) -> &'static str {
        if name == "organizer" {
            "ORGANIZER_ORIGIN"
        } else {
            "MARKETPLACE_ORIGIN"
        }
    }

    /// Session cookie name. Each site has its own so development sites on
    /// `localhost` with different ports never share a session.
    pub fn cookie_name(&self, base: &str) -> String {
        let prefix = if self.secure { "__Host-" } else { "" };
        format!("{prefix}{base}-{}", self.name)
    }

    pub fn is_local(&self) -> bool {
        let name = self.host.split(':').next().unwrap_or_default();
        !self.secure && (name == "localhost" || name == "127.0.0.1" || name.ends_with(".localhost"))
    }
}

#[derive(Clone, Debug)]
pub struct Sites {
    pub marketplace: Site,
    pub organizer: Site,
}

impl Sites {
    /// The site a request was addressed to, by its `Host` header.
    pub fn resolve(&self, headers: &HeaderMap) -> Option<&Site> {
        let host = headers.get(header::HOST)?.to_str().ok()?;
        [&self.organizer, &self.marketplace]
            .into_iter()
            .find(|site| site.host.eq_ignore_ascii_case(host))
    }
}

pub struct Config {
    pub host: IpAddr,
    pub port: u16,
    pub database_url: String,
    pub data_dir: PathBuf,
    pub files_dir: PathBuf,
    pub sites: Sites,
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
        let data_dir = PathBuf::from(optional("DATA_DIR").ok_or("DATA_DIR is required")?);
        let files_dir = env::var_os("FILES_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| data_dir.join("files"));
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let directory =
            |key: &str, default: PathBuf| env::var_os(key).map(PathBuf::from).unwrap_or(default);
        let marketplace = Site::new(
            "marketplace",
            &optional("MARKETPLACE_ORIGIN").unwrap_or_else(|| "http://localhost:3002".into()),
            directory(
                "MARKETPLACE_DIR",
                manifest.join("../../../apps/web/main/dist/client"),
            ),
        )?;
        let organizer = Site::new(
            "organizer",
            &optional("ORGANIZER_ORIGIN").unwrap_or_else(|| "http://localhost:3001".into()),
            directory(
                "ORGANIZER_DIR",
                manifest.join("../../../apps/web/organizer/dist/client"),
            ),
        )?;
        if marketplace.host.eq_ignore_ascii_case(&organizer.host) {
            return Err("MARKETPLACE_ORIGIN and ORGANIZER_ORIGIN must differ".into());
        }
        let trust_proxy = optional("TRUST_PROXY").as_deref() == Some("true");
        Ok(Self {
            host,
            port,
            database_url,
            data_dir,
            files_dir,
            sites: Sites {
                marketplace,
                organizer,
            },
            trust_proxy,
        })
    }
}
