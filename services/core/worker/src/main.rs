use std::error::Error;

use kemxtri_api::{
    backups,
    config::{Config, optional},
    durable, maintenance, notifications,
};
use kemxtri_postgres::{Pool, require_current};

fn main() -> Result<(), Box<dyn Error>> {
    let database_url = optional("DATABASE_URL").ok_or("DATABASE_URL is required")?;
    let pool = Pool::connect_with_retry(&database_url)?;
    require_current(&pool, &maintenance::migrations())?;
    let config = if maintenance::owns_schedule("worker")? {
        Some(Config::from_env()?)
    } else {
        None
    };
    println!("KEMXTRI Core Worker connected to PostgreSQL");

    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let (stop_durable, durable_stop) = tokio::sync::watch::channel(false);
            let durable = (!durable::compatibility_writer())
                .then(|| tokio::spawn(durable::consume(pool.clone(), durable_stop)));
            // Queued mail does not depend on the legacy writer: only Core enqueues it.
            let (stop_mail, mail_stop) = tokio::sync::watch::channel(false);
            let mail = tokio::spawn(notifications::consume(pool.clone(), mail_stop));
            let jobs = config.as_ref().map(|config| {
                backups::configure(config);
                maintenance::spawn(config, pool.clone(), "worker")
            });
            let stopped = tokio::signal::ctrl_c().await;
            let _ = stop_durable.send(true);
            let _ = stop_mail.send(true);
            if let Some(jobs) = jobs {
                maintenance::stop(jobs).await;
            }
            if let Some(durable) = durable {
                let _ = durable.await;
            }
            let _ = mail.await;
            stopped
        })?;
    Ok(())
}
