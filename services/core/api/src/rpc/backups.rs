//! Backup commands (Owner): what backups exist and which files the store holds.

use super::{Actor, BackupsListArgs, FilesSinceArgs};
use crate::backups::{self, BackupDto, FilesPageDto};
use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};

pub(super) fn backups_list(
    _: Option<&Actor>,
    _: &Tx<'_>,
    _: BackupsListArgs,
    _: &dyn Clock,
) -> Result<Vec<BackupDto>, CommandError> {
    Ok(backups::list())
}

pub(super) fn files_since(
    _: Option<&Actor>,
    _: &Tx<'_>,
    args: FilesSinceArgs,
    _: &dyn Clock,
) -> Result<FilesPageDto, CommandError> {
    backups::files_since(args.after.as_deref())
}
