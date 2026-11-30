#[cfg(feature = "client-types")]
mod client;
mod http;
mod inventory;
mod partners;
mod system;

use std::collections::HashMap;

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};
use serde::Serialize;
use serde_json::Value;

use kemxtri_inventory::{CategoryDto, ItemInput, OpnameInput, StockMovementInput};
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
    (
        list_inventory_items,
        Internal,
        inventory::list_inventory_items,
        &[],
        ListInventoryItemsArgs {},
        Vec<kemxtri_inventory::ItemDto>
    ),
    (
        list_inventory_categories,
        Internal,
        inventory::list_inventory_categories,
        &[],
        ListInventoryCategoriesArgs {},
        Vec<CategoryDto>
    ),
    (
        add_inventory_category,
        Internal,
        inventory::add_inventory_category,
        &[Topic::Inventory],
        AddInventoryCategoryArgs { input: CategoryDto },
        ()
    ),
    (
        update_inventory_category,
        Internal,
        inventory::update_inventory_category,
        &[Topic::Inventory],
        UpdateInventoryCategoryArgs { name: String, input: CategoryDto, expected_version: Option<f64> },
        ()
    ),
    (
        delete_inventory_categories,
        Internal,
        inventory::delete_inventory_categories,
        &[Topic::Inventory],
        DeleteInventoryCategoriesArgs { names: Vec<String> },
        ()
    ),
    (
        add_inventory_item,
        Internal,
        inventory::add_inventory_item,
        &[Topic::Inventory],
        AddInventoryItemArgs { input: ItemInput },
        kemxtri_inventory::ItemDto
    ),
    (
        update_inventory_item,
        Internal,
        inventory::update_inventory_item,
        &[Topic::Inventory],
        UpdateInventoryItemArgs { id: String, input: ItemInput },
        kemxtri_inventory::ItemDto
    ),
    (
        delete_inventory_items,
        Internal,
        inventory::delete_inventory_items,
        &[Topic::Inventory],
        DeleteInventoryItemsArgs { ids: Vec<String> },
        ()
    ),
    (
        record_inventory_stock_movement,
        Internal,
        inventory::record_inventory_stock_movement,
        &[Topic::Inventory, Topic::Finance],
        RecordInventoryStockMovementArgs { id: String, input: StockMovementInput },
        ()
    ),
    (
        list_inventory_stock_movements,
        Internal,
        inventory::list_inventory_stock_movements,
        &[],
        ListInventoryStockMovementsArgs {},
        Vec<kemxtri_inventory::StockMovementDto>
    ),
    (
        next_inventory_item_code,
        Internal,
        inventory::next_inventory_item_code,
        &[],
        NextInventoryItemCodeArgs {},
        String
    ),
    (
        wristband_material_stock,
        Internal,
        inventory::wristband_material_stock,
        &[],
        WristbandMaterialStockArgs { wristband_id: Option<String>, material: String, quantity: u32 },
        Option<crate::services::stock::WristbandMaterialDto>
    ),
    (
        list_inventory_opnames,
        Internal,
        inventory::list_inventory_opnames,
        &[],
        ListInventoryOpnamesArgs {},
        Vec<kemxtri_inventory::OpnameSummaryDto>
    ),
    (
        get_inventory_opname,
        Internal,
        inventory::get_inventory_opname,
        &[],
        GetInventoryOpnameArgs { id: String },
        kemxtri_inventory::OpnameDto
    ),
    (
        create_inventory_opname,
        Internal,
        inventory::create_inventory_opname,
        &[Topic::Inventory],
        CreateInventoryOpnameArgs { note: String, utc_offset_minutes: i32 },
        kemxtri_inventory::OpnameDto
    ),
    (
        save_inventory_opname,
        Internal,
        inventory::save_inventory_opname,
        &[Topic::Inventory],
        SaveInventoryOpnameArgs { id: String, input: OpnameInput },
        ()
    ),
    (
        post_inventory_opname,
        Internal,
        inventory::post_inventory_opname,
        &[Topic::Inventory, Topic::Finance],
        PostInventoryOpnameArgs { id: String },
        ()
    ),
    (
        delete_inventory_opname,
        Internal,
        inventory::delete_inventory_opname,
        &[Topic::Inventory],
        DeleteInventoryOpnameArgs { id: String },
        ()
    ),
];
