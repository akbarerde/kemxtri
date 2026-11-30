#[cfg(feature = "client-types")]
mod client;
mod http;
mod partners;
mod system;

use std::collections::HashMap;

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};
use serde::Serialize;
use serde_json::Value;

use kemxtri_partners::{PartnerInput, PartnerKind};

use crate::events::Topic;

#[cfg(feature = "client-types")]
pub use client::export_client;
pub use http::router;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum UserKind {
    Internal,
    Organizer,
    OrganizerStaff,
    Attendee,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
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
    #[cfg(feature = "client-types")]
    binding: fn(&mut specta::Types) -> client::Binding,
}

macro_rules! commands {
    ($(
        ($name:ident, $access:ident, $handler:path, $topics:expr,
        $args:ident { $($field:ident: $field_type:ty),* $(,)? }, $output:ty)
    ),* $(,)?) => {
        $(
            #[derive(serde::Deserialize)]
            #[cfg_attr(feature = "client-types", derive(specta::Type))]
            #[serde(rename_all = "camelCase")]
            struct $args {
                $( $field: $field_type, )*
            }
        )*

        fn registry() -> HashMap<&'static str, Command> {
            HashMap::from([$((stringify!($name), Command {
                access: Access::$access,
                topics: $topics,
                handler: |actor, tx, body, clock| {
                    let args: $args = serde_json::from_value(body).map_err(|_| http::invalid_arguments())?;
                    let result: $output = $handler(actor, tx, args, clock)?;
                    serde_json::to_value(result).map_err(|_| {
                        CommandError::database("The server could not format a reply.")
                    })
                },
                #[cfg(feature = "client-types")]
                binding: |types| client::binding::<$args, $output>(types, &[$(stringify!($field)),*]),
            })),*])
        }
    };
}

commands![
    (
        app_info,
        Public,
        system::app_info,
        &[],
        AppInfoArgs {},
        system::AppInfo
    ),
    (
        whoami,
        Signed,
        system::whoami,
        &[],
        WhoAmIArgs {},
        system::WhoAmI
    ),
    (
        list_partners,
        Internal,
        partners::list_partners,
        &[],
        ListPartnersArgs { kind: PartnerKind },
        Vec<kemxtri_partners::PartnerDto>
    ),
    (
        next_partner_code,
        Internal,
        partners::next_partner_code,
        &[],
        NextPartnerCodeArgs { kind: PartnerKind },
        String
    ),
    (
        add_partner,
        Internal,
        partners::add_partner,
        &[Topic::Partners],
        AddPartnerArgs { kind: PartnerKind, input: PartnerInput },
        kemxtri_partners::PartnerDto
    ),
    (
        update_partner,
        Internal,
        partners::update_partner,
        &[Topic::Partners],
        UpdatePartnerArgs { id: String, input: PartnerInput },
        kemxtri_partners::PartnerDto
    ),
    (
        set_partner_active,
        Internal,
        partners::set_partner_active,
        &[Topic::Partners],
        SetPartnerActiveArgs { id: String, active: bool },
        kemxtri_partners::PartnerDto
    ),
    (
        delete_partners,
        Internal,
        partners::delete_partners,
        &[Topic::Partners],
        DeletePartnersArgs { ids: Vec<String> },
        ()
    ),
];
