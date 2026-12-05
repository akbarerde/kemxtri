use std::error::Error;

use kemxtri_core_api::{
    backups,
    config::{Config, optional},
    maintenance,
};
use kemxtri_postgres::{Pool, require_current};

fn main() -> Result<(), Box<dyn Error>> {
    let database_url = optional("DATABASE_URL").ok_or("DATABASE_URL is required")?;
    let pool = Pool::connect_with_retry(&database_url)?;
    let config = if maintenance::owns_schedule("worker")? {
        require_current(&pool, &maintenance::migrations())?;
        Some(Config::from_env()?)
    } else {
        None
    };
    println!("KEMXTRI Core Worker connected to PostgreSQL");

    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let jobs = config.as_ref().map(|config| {
                backups::configure(config);
                maintenance::spawn(config, pool.clone(), "worker")
            });
            let stopped = tokio::signal::ctrl_c().await;
            if let Some(jobs) = jobs {
                maintenance::stop(jobs).await;
            }
            stopped
        })?;
    Ok(())
}
