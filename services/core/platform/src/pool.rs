use std::time::{Duration, Instant};

use postgres::{Config, NoTls};
use r2d2_postgres::PostgresConnectionManager;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("Invalid PostgreSQL connection settings.")]
    InvalidConfig,
    #[error("PostgreSQL connection pool error: {0}")]
    Pool(#[from] r2d2::Error),
    #[error("PostgreSQL error: {0}")]
    Postgres(#[from] postgres::Error),
    #[error("Migration {module} v{version} is out of order.")]
    InvalidMigrationOrder { module: String, version: i64 },
    #[error("error.newerData: {module} v{version} was saved by a newer KEMXTRI server.")]
    NewerData { module: String, version: i32 },
    #[error("Apply the release migration for {module} v{version} before starting the service.")]
    PendingMigration { module: String, version: usize },
}

#[derive(Clone)]
pub struct Pool {
    pub(crate) connections: r2d2::Pool<PostgresConnectionManager<NoTls>>,
    pub(crate) config: Config,
}

impl Pool {
    pub fn connect(url: &str) -> Result<Self, DbError> {
        let pool = Self::start(url)?;
        pool.connections.get()?;
        Ok(pool)
    }

    pub fn connect_with_retry(url: &str) -> Result<Self, DbError> {
        let pool = Self::start(url)?;
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let wait =
                Duration::from_secs(2).min(deadline.saturating_duration_since(Instant::now()));
            match pool.connections.get_timeout(wait) {
                Ok(_) => return Ok(pool),
                Err(error) if Instant::now() >= deadline => return Err(error.into()),
                Err(error) => eprintln!("Waiting for PostgreSQL: {error}"),
            }
        }
    }

    fn start(url: &str) -> Result<Self, DbError> {
        let mut config: Config = url.parse().map_err(|_| DbError::InvalidConfig)?;
        config.connect_timeout(CONNECT_TIMEOUT);
        let manager = PostgresConnectionManager::new(config.clone(), NoTls);
        let connections = r2d2::Pool::builder()
            .max_size(16)
            .min_idle(Some(1))
            .connection_timeout(CONNECT_TIMEOUT)
            .build_unchecked(manager);
        Ok(Self {
            connections,
            config,
        })
    }
}
