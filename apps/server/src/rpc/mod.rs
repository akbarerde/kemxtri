mod http;
mod system;

use std::collections::HashMap;

use kemxtri_kernel::clock::Clock;
use kemxtri_pg::{Tx, error::CommandError};
use serde::Serialize;
use serde_json::Value;

use crate::events::Topic;

pub use http::router;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UserKind {
    Internal,
    Organizer,
    OrganizerStaff,
    Attendee,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Role {
    Owner,
    Staff,
}

pub struct Actor {
    pub user_id: String,
    pub kind: UserKind,
    pub role: Option<Role>,
    pub device_id: Option<String>,
    pub name: String,
    pub email: String,
}

#[derive(Clone, Copy)]
pub enum Access {
    Public,
    Signed,
    Internal,
    Owner,
}

impl Access {
    fn authorize(self, actor: Option<&Actor>) -> Result<(), CommandError> {
        if matches!(self, Self::Public) {
            return Ok(());
        }
        let actor = actor.ok_or_else(CommandError::signed_out)?;
        let internal = actor.kind == UserKind::Internal;
        let permitted = match self {
            Self::Public | Self::Signed => true,
            Self::Internal => internal,
            Self::Owner => internal && actor.role == Some(Role::Owner),
        };
        if permitted {
            Ok(())
        } else {
            Err(CommandError::forbidden())
        }
    }
}

type Handler = fn(Option<&Actor>, &Tx<'_>, Value, &dyn Clock) -> Result<Value, CommandError>;

#[derive(Clone, Copy)]
struct Command {
    access: Access,
    handler: Handler,
    topics: &'static [Topic],
}

macro_rules! commands {
    ($(($name:ident, $access:ident, $handler:path, $topics:expr)),* $(,)?) => {
        fn registry() -> HashMap<&'static str, Command> {
            HashMap::from([$(
                (stringify!($name), Command { access: Access::$access, handler: $handler, topics: $topics }),
            )*])
        }
    };
}

commands![
    (app_info, Public, system::app_info, &[]),
    (whoami, Signed, system::whoami, &[]),
];
