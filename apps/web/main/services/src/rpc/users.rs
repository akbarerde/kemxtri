//! User management commands (Owner).

use super::{Actor, InviteUserArgs, ListUsersArgs, SetUserDisabledArgs, SetUserRoleArgs};
use crate::services::users::{self, UserDto};
use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};

pub(super) fn list_users(
    _: Option<&Actor>,
    tx: &Tx<'_>,
    _: ListUsersArgs,
    _: &dyn Clock,
) -> Result<Vec<UserDto>, CommandError> {
    users::list(tx)
}

pub(super) fn invite_user(
    actor: Option<&Actor>,
    tx: &Tx<'_>,
    args: InviteUserArgs,
    _: &dyn Clock,
) -> Result<UserDto, CommandError> {
    let actor = actor.ok_or_else(CommandError::signed_out)?;
    users::invite(tx, actor, &args.email, &args.name, args.role)
}

pub(super) fn set_user_role(
    _: Option<&Actor>,
    tx: &Tx<'_>,
    args: SetUserRoleArgs,
    _: &dyn Clock,
) -> Result<UserDto, CommandError> {
    users::set_role(tx, &args.id, args.role)
}

pub(super) fn set_user_disabled(
    _: Option<&Actor>,
    tx: &Tx<'_>,
    args: SetUserDisabledArgs,
    _: &dyn Clock,
) -> Result<UserDto, CommandError> {
    users::set_disabled(tx, &args.id, args.disabled)
}
