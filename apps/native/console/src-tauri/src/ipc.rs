//! Typed IPC: the tauri-specta builder and the generated TypeScript bindings.

use std::path::Path;

use tauri_specta::{Builder, collect_commands};

use crate::commands;

/// Where the bindings live, relative to this crate's manifest directory.
pub const BINDINGS_PATH: &str = "../src/lib/ipc/bindings.ts";

/// Registers every command exposed to the frontend.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            commands::system::app_info,
            commands::backup::backup_info,
            commands::backup::backup_now,
            commands::backup::inspect_backup,
            commands::backup::restore_backup,
            commands::projects::list_projects,
            commands::projects::get_project,
            commands::projects::create_project,
            commands::projects::update_project,
            commands::projects::delete_project,
            commands::project_file::export_project,
            commands::project_file::inspect_project_file,
            commands::project_file::import_project,
            commands::projects::list_wristbands,
            commands::projects::get_wristband,
            commands::projects::add_wristband,
            commands::projects::update_wristband,
            commands::projects::delete_wristband,
            commands::projects::list_categories,
            commands::inventory::list_inventory_items,
            commands::inventory::list_inventory_categories,
            commands::inventory::add_inventory_category,
            commands::inventory::update_inventory_category,
            commands::inventory::delete_inventory_categories,
            commands::inventory::add_inventory_item,
            commands::inventory::update_inventory_item,
            commands::inventory::delete_inventory_items,
            commands::inventory::record_inventory_stock_movement,
            commands::inventory::list_inventory_stock_movements,
            commands::inventory::next_inventory_item_code,
            commands::inventory::wristband_material_stock,
            commands::inventory::list_inventory_opnames,
            commands::inventory::get_inventory_opname,
            commands::inventory::create_inventory_opname,
            commands::inventory::save_inventory_opname,
            commands::inventory::post_inventory_opname,
            commands::inventory::delete_inventory_opname,
            commands::partners::list_partners,
            commands::partners::next_partner_code,
            commands::partners::add_partner,
            commands::partners::update_partner,
            commands::partners::set_partner_active,
            commands::partners::delete_partners,
            commands::purchasing::list_purchasing_documents,
            commands::purchasing::related_purchasing_documents,
            commands::purchasing::delete_purchasing_draft,
            commands::purchasing::get_purchase_order,
            commands::purchasing::create_purchase_order,
            commands::purchasing::save_purchase_order,
            commands::purchasing::send_purchase_order,
            commands::purchasing::cancel_purchase_order,
            commands::purchasing::get_goods_receipt,
            commands::purchasing::create_goods_receipt,
            commands::purchasing::save_goods_receipt,
            commands::purchasing::receive_goods_receipt,
            commands::purchasing::void_goods_receipt,
            commands::purchasing::get_purchase_bill,
            commands::purchasing::create_purchase_bill,
            commands::purchasing::save_purchase_bill,
            commands::purchasing::post_purchase_bill,
            commands::purchasing::void_purchase_bill,
            commands::purchasing::get_payment_made,
            commands::purchasing::record_payment_made,
            commands::purchasing::void_payment_made,
            commands::dashboard::dashboard_overview,
            commands::history::export_history,
            commands::history::search_codes,
            commands::history::code_totals,
            commands::artwork::inspect_artwork_file,
            commands::artwork::import_artwork,
            commands::artwork::set_artwork_fit,
            commands::artwork::get_artwork,
            commands::artwork::remove_artwork,
            commands::preview::wristband_preview,
            commands::canvas::get_layout,
            commands::canvas::save_layout,
            commands::canvas::layout_presets,
            commands::canvas::element_shapes,
            commands::canvas::record_preview,
            commands::canvas::check_layout,
            commands::canvas::text_metrics,
            commands::generate::generate_plan,
            commands::generate::generate,
            commands::generate::cancel_generate,
            commands::generate::sheet_preview,
            commands::dataset::get_data,
            commands::dataset::preview_data_file,
            commands::dataset::import_data_file,
            commands::dataset::check_data_append,
            commands::dataset::append_data_file,
            commands::dataset::check_data_columns,
            commands::dataset::create_data,
            commands::dataset::list_data_rows,
            commands::dataset::export_data_csv,
            commands::dataset::lock_data,
            commands::dataset::unlock_data,
        ])
        // One source for the canvas limits: the editor clamps to what saving checks.
        .constant("CANVAS_LIMITS", kemxtri_merge::canvas_limits())
}

/// Writes the TypeScript bindings for [`specta_builder`] to `path`.
pub fn export_bindings(path: &Path) -> Result<(), specta_typescript::Error> {
    specta_builder().export(specta_typescript::Typescript::default(), path)
}
