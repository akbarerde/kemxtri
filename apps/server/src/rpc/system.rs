use kemxtri_kernel::clock::Clock;
use kemxtri_pg::{Tx, error::CommandError};
use serde_json::{Value, json};

use super::Actor;

pub(super) fn app_info(
    _: Option<&Actor>,
    _: &Tx<'_>,
    _: Value,
    clock: &dyn Clock,
) -> Result<Value, CommandError> {
    Ok(json!({
        "apiVersion": 1,
        "serverTimeMs": clock.now_unix_ms(),
    }))
}

pub(super) fn whoami(
    actor: Option<&Actor>,
    _: &Tx<'_>,
    _: Value,
    _: &dyn Clock,
) -> Result<Value, CommandError> {
    let actor = actor.ok_or_else(CommandError::signed_out)?;
    Ok(json!({
        "userId": actor.user_id,
        "kind": actor.kind,
        "role": actor.role,
        "name": actor.name,
        "email": actor.email,
    }))
}
