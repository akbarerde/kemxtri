//! Use cases that span modules. Modules never depend on each other; they
//! meet only here, through their public APIs. Each function runs on the
//! caller's transaction.

pub mod dashboard;
pub mod finance;
pub mod ledger;
pub mod organizer;
pub mod partners;
pub mod production;
pub mod purchasing;
pub mod reports;
pub mod sales;
pub mod stock;
pub mod studio_directory;
pub mod studio_projects;
pub mod uid_capacity;
pub mod users;

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Audit, ModuleMigrations, error::CommandError};

use crate::rpc::Actor;

pub(crate) const HUB_PROJECTIONS: &str =
    include_str!("../../../migrations/202612050001_hub_projections.sql");

/// The Studio registry trigger that keeps reserved UIDs out of the registry. The
/// import reset recreates the Studio schema and applies it again.
pub(crate) const UID_CAPACITY_GUARD: &str =
    include_str!("../../../migrations/202612060001_uid_capacity_guard.sql");

/// Every ERP module's migrations, in the order they are applied.
pub fn migrations() -> Vec<ModuleMigrations> {
    vec![
        kemxtri_partners::migrations(),
        kemxtri_studio_directory::migrations(),
        kemxtri_inventory::migrations(),
        kemxtri_sales::migrations(),
        kemxtri_purchasing::migrations(),
        kemxtri_finance::migrations(),
        kemxtri_organizer::migrations(),
        ModuleMigrations {
            module: "hub_data",
            schema: "system",
            steps: &[(
                1,
                concat!(
                    include_str!("../../../migrations/202612050001_hub_data.sql"),
                    include_str!("../../../migrations/202612050001_hub_projections.sql")
                ),
            )],
        },
        ModuleMigrations {
            module: "organizer_onboarding",
            schema: "organizers",
            steps: &[
                (
                    1,
                    concat!(
                        include_str!(
                            "../../../migrations/202612050002_organizer_legacy_profiles.sql"
                        ),
                        include_str!(
                            "../../../migrations/202612050002_organizer_legacy_profiles_backfill.sql"
                        )
                    ),
                ),
                (
                    2,
                    include_str!("../../../migrations/202612050003_organizer_applications.sql"),
                ),
                (
                    3,
                    include_str!("../../../migrations/202612070001_organizer_verification.sql"),
                ),
                (
                    4,
                    include_str!(
                        "../../../migrations/202612070002_organizer_verification_queue.sql"
                    ),
                ),
            ],
        },
        ModuleMigrations {
            module: kemxtri_activities::MODULE,
            schema: kemxtri_activities::SCHEMA,
            steps: &[(1, kemxtri_activities::MIGRATION)],
        },
        kemxtri_organizer::catalog::migrations(),
        crate::design::MIGRATIONS,
        crate::access::MIGRATIONS,
        ModuleMigrations {
            module: "wristband_uid_capacity",
            schema: "wristbands",
            steps: &[(
                1,
                concat!(
                    include_str!("../../../migrations/202612060001_uid_capacity.sql"),
                    include_str!("../../../migrations/202612060001_uid_capacity_guard.sql")
                ),
            )],
        },
    ]
}

/// Who is writing, as the audit columns record it.
pub fn audit(actor: Option<&Actor>, clock: &dyn Clock) -> Result<Audit, CommandError> {
    let actor = actor.ok_or_else(CommandError::signed_out)?;
    Ok(Audit::new(actor.user_id.clone(), clock.now_unix_ms()))
}
