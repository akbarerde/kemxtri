use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};
use serde::Serialize;

use super::{Actor, AppInfoArgs, Role, UserKind, WhoAmIArgs};

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct AppInfo {
    pub api_version: u32,
    #[cfg_attr(feature = "client-types", specta(type = specta_typescript::Number))]
    pub server_time_ms: i64,
}

#[derive(Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub(super) struct WhoAmI {
    pub user_id: String,
    pub kind: UserKind,
    pub role: Option<Role>,
    pub name: String,
    pub email: String,
}

pub(super) fn app_info(
    _: Option<&Actor>,
    _: &Tx<'_>,
    _: AppInfoArgs,
    clock: &dyn Clock,
) -> Result<AppInfo, CommandError> {
    Ok(AppInfo {
        api_version: 1,
        server_time_ms: clock.now_unix_ms(),
    })
}

pub(super) fn whoami(
    actor: Option<&Actor>,
    _: &Tx<'_>,
    _: WhoAmIArgs,
    _: &dyn Clock,
) -> Result<WhoAmI, CommandError> {
    let actor = actor.ok_or_else(CommandError::signed_out)?;
    Ok(WhoAmI {
        user_id: actor.user_id.clone(),
        kind: actor.kind,
        role: actor.role,
        name: actor.name.clone(),
        email: actor.email.clone(),
    })
}
