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
    hostname: String,
    pub secure: bool,
    pub dir: PathBuf,
}

impl Site {
    pub(crate) fn new(name: &'static str, origin: &str, dir: PathBuf) -> Result<Self, String> {
        let url = url::Url::parse(origin)
            .map_err(|_| format!("{} must be an HTTP origin", Self::variable(name)))?;
        let canonical = url.origin().ascii_serialization();
        if !matches!(url.scheme(), "https" | "http") || origin.trim_end_matches('/') != canonical {
            return Err(format!("{} must be an HTTP origin", Self::variable(name)));
        }
        let hostname = url
            .host_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("{} must be an HTTP origin", Self::variable(name)))?;
        let host = url
            .port()
            .map_or_else(|| hostname.clone(), |port| format!("{hostname}:{port}"));
        Ok(Self {
            name,
            secure: url.scheme() == "https",
            origin: canonical,
            host,
            hostname,
            dir,
        })
    }

    fn variable(name: &str) -> &'static str {
        match name {
            "organizer" => "ORGANIZER_ORIGIN",
            "team" => "TEAM_ORIGIN",
            _ => "MARKETPLACE_ORIGIN",
        }
    }

    /// Session cookie name. Each site has its own so development sites on
    /// `localhost` with different ports never share a session.
    pub fn cookie_name(&self, base: &str) -> String {
        let prefix = if self.secure { "__Host-" } else { "" };
        format!("{prefix}{base}-{}", self.name)
    }

    pub fn is_local(&self) -> bool {
        let name = self.hostname.as_str();
        !self.secure && (name == "localhost" || name == "127.0.0.1" || name.ends_with(".localhost"))
    }

    fn matches_hostname(&self, hostname: &str) -> bool {
        self.hostname
            .trim_end_matches('.')
            .eq_ignore_ascii_case(hostname.trim_end_matches('.'))
    }
}

#[derive(Clone, Debug)]
pub struct Sites {
    pub marketplace: Site,
    pub organizer: Site,
    pub team: Option<Site>,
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
    /// Largest organizer proof Core accepts (`ORGANIZER_DOCUMENT_MAX_BYTES`).
    pub organizer_document_max_bytes: usize,
    /// National holidays and collective leave as WIB dates for review deadlines
    /// (`ORGANIZER_HOLIDAYS`, comma-separated `YYYY-MM-DD`).
    pub organizer_holidays: Vec<time::Date>,
}

/// Default and ceiling for one proof file: large enough for a phone photo or a scan.
pub const DEFAULT_DOCUMENT_MAX_BYTES: usize = 5 * 1024 * 1024;
const CEILING_DOCUMENT_MAX_BYTES: usize = 20 * 1024 * 1024;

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
            &optional("MARKETPLACE_ORIGIN").unwrap_or_else(|| "http://localhost:3000".into()),
            directory(
                "MARKETPLACE_DIR",
                manifest.join("../../../apps/web/main/dist/client"),
            ),
        )?;
        let organizer = Site::new(
            "organizer",
            &optional("ORGANIZER_ORIGIN").unwrap_or_else(|| "http://localhost:3002".into()),
            directory(
                "ORGANIZER_DIR",
                manifest.join("../../../apps/web/organizer/dist/client"),
            ),
        )?;
        if marketplace.host.eq_ignore_ascii_case(&organizer.host) {
            return Err("MARKETPLACE_ORIGIN and ORGANIZER_ORIGIN must differ".into());
        }
        let oidc_enabled = optional("OIDC_ISSUER").is_some();
        if oidc_enabled {
            for site in [&marketplace, &organizer] {
                if !site.secure && !site.is_local() {
                    return Err(format!(
                        "{} must use HTTPS outside localhost with OIDC",
                        Site::variable(site.name)
                    ));
                }
            }
        }
        let team = optional("TEAM_ORIGIN")
            .or_else(|| {
                (marketplace.is_local() && organizer.is_local())
                    .then(|| "http://localhost:3003".into())
            })
            .map(|origin| Site::new("team", &origin, PathBuf::new()))
            .transpose()?;
        if let Some(team) = &team {
            if !team.secure && !team.is_local() {
                return Err("TEAM_ORIGIN must use HTTPS outside localhost".into());
            }
            if team.host.eq_ignore_ascii_case(&marketplace.host)
                || team.host.eq_ignore_ascii_case(&organizer.host)
            {
                return Err(
                    "TEAM_ORIGIN must differ from MARKETPLACE_ORIGIN and ORGANIZER_ORIGIN".into(),
                );
            }
        } else if oidc_enabled {
            return Err("TEAM_ORIGIN is required for OIDC".into());
        }
        if oidc_enabled {
            let sites = [
                (&marketplace, "MARKETPLACE_DOMAIN"),
                (&organizer, "ORGANIZER_DOMAIN"),
            ];
            let auth_domain = optional("AUTH_DOMAIN");
            let mut seen = Vec::<&Site>::new();
            for (site, domain_variable) in sites
                .into_iter()
                .chain(team.as_ref().map(|site| (site, "TEAM_DOMAIN")))
            {
                if seen.iter().any(|other| {
                    (!site.is_local() || !other.is_local())
                        && site.matches_hostname(&other.hostname)
                }) {
                    return Err("OIDC web applications must use different hostnames outside local HTTP development".into());
                }
                if optional(domain_variable).is_some_and(|domain| !site.matches_hostname(&domain)) {
                    return Err(format!(
                        "{} must match {domain_variable}",
                        Site::variable(site.name)
                    ));
                }
                if auth_domain
                    .as_deref()
                    .is_some_and(|domain| site.matches_hostname(domain))
                {
                    return Err("AUTH_DOMAIN must use its own hostname with OIDC".into());
                }
                seen.push(site);
            }
        }
        let trust_proxy = optional("TRUST_PROXY").as_deref() == Some("true");
        let organizer_document_max_bytes = match optional("ORGANIZER_DOCUMENT_MAX_BYTES") {
            None => DEFAULT_DOCUMENT_MAX_BYTES,
            Some(value) => value
                .parse::<usize>()
                .ok()
                .filter(|bytes| (1..=CEILING_DOCUMENT_MAX_BYTES).contains(bytes))
                .ok_or("ORGANIZER_DOCUMENT_MAX_BYTES must be 1 to 20971520")?,
        };
        let date_format = time::format_description::parse_borrowed::<2>("[year]-[month]-[day]")
            .map_err(|error| error.to_string())?;
        let organizer_holidays = optional("ORGANIZER_HOLIDAYS")
            .iter()
            .flat_map(|list| list.split(','))
            .map(|date| {
                time::Date::parse(date.trim(), &date_format)
                    .map_err(|_| "ORGANIZER_HOLIDAYS must list YYYY-MM-DD dates".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            host,
            port,
            database_url,
            data_dir,
            files_dir,
            sites: Sites {
                marketplace,
                organizer,
                team,
            },
            trust_proxy,
            organizer_document_max_bytes,
            organizer_holidays,
        })
    }
}
