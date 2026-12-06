use std::time::{Duration, Instant};

use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_postgres::{ModuleMigrations, Pool, SYSTEM_MIGRATIONS, run};
use tokio::{sync::watch, task::JoinHandle};

use crate::{
    auth, backups,
    config::{self, Config},
    services,
};

pub fn migrations() -> Vec<ModuleMigrations> {
    let mut modules = vec![SYSTEM_MIGRATIONS, auth::MIGRATIONS];
    modules.extend(services::migrations());
    // Last: the `notifications` schema itself comes from the Hub data migration.
    modules.push(crate::notifications::MIGRATIONS);
    modules
}

pub fn owns_schedule(process: &str) -> Result<bool, &'static str> {
    match config::optional("KEMXTRI_SCHEDULE_OWNER").as_deref() {
        None | Some("api") => Ok(process == "api"),
        Some("worker") => Ok(process == "worker"),
        Some(_) => Err("KEMXTRI_SCHEDULE_OWNER must be api or worker"),
    }
}

pub struct Schedule {
    stop: watch::Sender<bool>,
    tasks: [JoinHandle<()>; 3],
}

impl Schedule {
    pub fn stop_signal(&self) -> watch::Sender<bool> {
        self.stop.clone()
    }
}

pub fn spawn(config: &Config, pool: Pool, process: &'static str) -> Schedule {
    println!("Maintenance scheduler started owner={process}");
    let (stop, stopping) = watch::channel(false);
    Schedule {
        stop,
        tasks: [
            backups::spawn_job(config, process, stopping.clone()),
            tokio::spawn(purge_expired(pool.clone(), process, stopping.clone())),
            tokio::spawn(alert_overdue_rounds(pool, process, stopping)),
        ],
    }
}

pub async fn stop(schedule: Schedule) {
    let _ = schedule.stop.send(true);
    for task in schedule.tasks {
        let _ = task.await;
    }
}

async fn purge_expired(pool: Pool, process: &str, mut stop: watch::Receiver<bool>) {
    const HOUR_MS: i64 = 60 * 60 * 1000;
    const RETENTION_MS: i64 = 7 * 24 * HOUR_MS;
    let mut interval = tokio::time::interval(Duration::from_secs(3600));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            biased;
            _ = stop.changed() => return,
            _ = interval.tick() => {}
        }
        let started = Instant::now();
        let result = run(&pool, |tx| {
            let now = SystemClock.now_unix_ms();
            let due = tx.execute(
                "INSERT INTO system.settings (key, value)
                 VALUES ('maintenance.expiry', $1::bigint::text)
                 ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value
                 WHERE system.settings.value::bigint <= $2",
                &[&now, &(now - HOUR_MS)],
            )?;
            if due == 0 {
                return Ok(false);
            }
            tx.query_one(
                "SELECT system.expire_idempotency($1)",
                &[&(now - RETENTION_MS)],
            )?;
            tx.batch(
                "DELETE FROM accounts.sessions WHERE expires_at <= now();
                 DELETE FROM accounts.links WHERE expires_at <= now();
                 DELETE FROM accounts.oidc_flows WHERE expires_at <= now();
                 DELETE FROM accounts.oidc_handoffs WHERE expires_at <= now();
                 DELETE FROM accounts.oidc_signouts WHERE expires_at <= now();
                 DELETE FROM accounts.attempts WHERE until <= now();",
            )?;
            Ok(true)
        })
        .await;
        match result {
            Ok(true) => println!(
                "Maintenance complete job=expiry owner={process} duration_ms={}",
                started.elapsed().as_millis()
            ),
            Ok(false) => (),
            Err(_) => eprintln!("Maintenance failed job=expiry owner={process}"),
        }
    }
}

/// Raises the alert for every organizer verification round whose deadline has passed with
/// no decision (F02-03). Each round is alerted once, so a repeated pass changes nothing.
async fn alert_overdue_rounds(pool: Pool, process: &str, mut stop: watch::Receiver<bool>) {
    let mut interval = tokio::time::interval(Duration::from_secs(300));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tokio::select! {
            biased;
            _ = stop.changed() => return,
            _ = interval.tick() => {}
        }
        let result = run(&pool, |tx| {
            kemxtri_organizer::verification_queue::raise_overdue(tx, SystemClock.now_unix_ms())
        })
        .await;
        match result {
            Ok(alerted) if !alerted.is_empty() => println!(
                "Maintenance complete job=verification-overdue owner={process} rounds={}",
                alerted.len()
            ),
            Ok(_) => (),
            Err(_) => eprintln!("Maintenance failed job=verification-overdue owner={process}"),
        }
    }
}
