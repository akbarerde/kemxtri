use std::{env, error::Error};

use kemxtri_postgres::Pool;

fn main() -> Result<(), Box<dyn Error>> {
    let database_url = env::var("DATABASE_URL")
        .ok()
        .filter(|url| !url.trim().is_empty())
        .ok_or("DATABASE_URL is required")?;
    let _pool = Pool::connect_with_retry(&database_url)?;
    println!("KEMXTRI Core Worker connected to PostgreSQL");

    // Deployment jobs and durable consumers are added in F01-05 and F01-08.
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(tokio::signal::ctrl_c())?;
    Ok(())
}
