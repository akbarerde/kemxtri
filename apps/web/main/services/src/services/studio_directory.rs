//! The studio directory as the ERP reads it: the wristband and project facts
//! Inventory and Sales need, instead of opening Studio's modules.

use kemxtri_kernel::message::Message;
use kemxtri_postgres::{Audit, Tx, error::CommandError};
use kemxtri_studio_directory::{StudioDirectory, WristbandRow};

pub fn wristband(tx: &Tx<'_>, audit: &Audit, id: &str) -> Result<WristbandRow, CommandError> {
    StudioDirectory::new(tx, audit)
        .wristband(id)?
        .ok_or_else(|| {
            CommandError::not_found(
                Message::new("error.notFound")
                    .with("entity", Message::new("error.label.wristband")),
            )
        })
}

pub fn wristbands(tx: &Tx<'_>, audit: &Audit) -> Result<Vec<WristbandRow>, CommandError> {
    Ok(StudioDirectory::new(tx, audit).wristbands()?)
}
