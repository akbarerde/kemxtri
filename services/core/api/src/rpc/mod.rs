mod backups;
mod bundles;
#[cfg(feature = "client-types")]
mod client;
mod dashboard;
mod finance;
mod http;
mod inventory;
mod organizer;
mod partners;
mod purchasing;
mod reports;
mod sales;
mod studio;
mod system;
mod users;

use std::collections::HashMap;

use kemxtri_kernel::clock::Clock;
use kemxtri_postgres::{Tx, error::CommandError};
use serde::Serialize;
use serde_json::Value;

use kemxtri_inventory::{CategoryDto, ItemInput, OpnameInput, StockMovementInput};
use kemxtri_partners::{PartnerInput, PartnerKind};
use kemxtri_purchasing::{
    GoodsReceiptDto, PaymentMadeDto, PurchaseBillDto, PurchaseOrderDto, PurchaseSummaryDto,
};
use kemxtri_sales::{SalesCompany, SalesDocumentDto, SalesOrderProgressDto, SalesSummaryDto};

use crate::events::Topic;

pub use bundles::router as bundles_router;
#[cfg(feature = "client-types")]
pub use client::export_client;
pub use http::router;
pub(crate) use http::{
    RPC_BODY_LIMIT, RPC_TIMEOUT, Reply, Rpc, apply_legacy_studio_review, status_for,
};
pub(crate) use studio::{
    guard_wristband, production_command, resolve_production_review, retirement_scope,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum UserKind {
    Internal,
    Organizer,
    OrganizerStaff,
    Attendee,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, serde::Deserialize)]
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
    pub(crate) fn authorize(self, actor: Option<&Actor>) -> Result<(), CommandError> {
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

/// A Generate run the facts of a wristband carry.
#[derive(serde::Deserialize)]
#[cfg_attr(feature = "client-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct ExportRunFactsInput {
    id: String,
    scope: String,
    first_row: u32,
    last_row: u32,
    first_sheet: u32,
    last_sheet: u32,
    #[cfg_attr(feature = "client-types", specta(type = specta_typescript::Number))]
    generated_at_ms: i64,
}

type Handler = fn(Option<&Actor>, &Tx<'_>, Value, &dyn Clock) -> Result<Value, CommandError>;

#[derive(Clone, Copy)]
struct Command {
    access: Access,
    app: Option<crate::auth::policy::SessionApp>,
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
                app: command_app(stringify!($name)),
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

fn command_app(name: &str) -> Option<crate::auth::policy::SessionApp> {
    use crate::auth::policy::SessionApp::{Console, Studio};

    match name {
        "app_info"
        | "whoami"
        | "list_inventory_items"
        | "list_inventory_categories"
        | "wristband_material_stock"
        | "studio_list_projects" => None,
        "studio_project_facts"
        | "studio_wristband_facts"
        | "studio_delete_facts"
        | "production_take"
        | "production_return"
        | "production_event"
        | "studio_reservations"
        | "codes_register"
        | "codes_reserve_range"
        | "codes_retire"
        | "codes_search"
        | "codes_counts"
        | "studio_checkout"
        | "studio_release" => Some(Studio),
        _ => Some(Console),
    }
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
    (
        sales_list_documents,
        Internal,
        sales::sales_list_documents,
        &[],
        SalesListDocumentsArgs { kind: kemxtri_sales::SalesKind, utc_offset_minutes: i32 },
        Vec<SalesSummaryDto>
    ),
    (
        sales_get_document,
        Internal,
        sales::sales_get_document,
        &[],
        SalesGetDocumentArgs { kind: kemxtri_sales::SalesKind, id: String, utc_offset_minutes: i32 },
        SalesDocumentDto
    ),
    (
        sales_create_draft,
        Internal,
        sales::sales_create_draft,
        &[Topic::Sales],
        SalesCreateDraftArgs { kind: kemxtri_sales::SalesKind, customer_id: String, utc_offset_minutes: i32 },
        String
    ),
    (
        sales_create_from,
        Internal,
        sales::sales_create_from,
        &[Topic::Sales],
        SalesCreateFromArgs { kind: kemxtri_sales::SalesKind, source_id: String, utc_offset_minutes: i32 },
        String
    ),
    (
        sales_save_quotation,
        Internal,
        sales::sales_save_quotation,
        &[Topic::Sales],
        SalesSaveQuotationArgs { id: String, customer_id: String, input: kemxtri_sales::SalesDraftInput },
        ()
    ),
    (
        sales_save_order,
        Internal,
        sales::sales_save_order,
        &[Topic::Sales],
        SalesSaveOrderArgs { id: String, customer_id: String, project_id: Option<String>, input: kemxtri_sales::SalesDraftInput },
        ()
    ),
    (
        sales_save_delivery,
        Internal,
        sales::sales_save_delivery,
        &[Topic::Sales],
        SalesSaveDeliveryArgs { id: String, input: kemxtri_sales::SalesChildDraftInput },
        ()
    ),
    (
        sales_save_invoice,
        Internal,
        sales::sales_save_invoice,
        &[Topic::Sales],
        SalesSaveInvoiceArgs { id: String, input: kemxtri_sales::SalesChildDraftInput },
        ()
    ),
    (
        sales_delete_draft,
        Internal,
        sales::sales_delete_draft,
        &[Topic::Sales],
        SalesDeleteDraftArgs { kind: kemxtri_sales::SalesKind, id: String },
        ()
    ),
    (
        sales_finalize,
        Internal,
        sales::sales_finalize,
        &[Topic::Sales, Topic::Finance],
        SalesFinalizeArgs { kind: kemxtri_sales::SalesKind, id: String },
        ()
    ),
    (
        sales_order_progress,
        Internal,
        sales::sales_order_progress,
        &[],
        SalesOrderProgressArgs { id: String },
        Vec<SalesOrderProgressDto>
    ),
    (
        sales_record_payment,
        Internal,
        sales::sales_record_payment,
        &[Topic::Sales, Topic::Finance],
        SalesRecordPaymentArgs { invoice_id: String, input: kemxtri_sales::SalesPaymentInput, account_id: String, utc_offset_minutes: i32 },
        String
    ),
    (
        sales_accept_quotation,
        Internal,
        sales::sales_accept_quotation,
        &[Topic::Sales],
        SalesAcceptQuotationArgs { id: String },
        ()
    ),
    (
        sales_reject_quotation,
        Internal,
        sales::sales_reject_quotation,
        &[Topic::Sales],
        SalesRejectQuotationArgs { id: String },
        ()
    ),
    (
        sales_cancel_order,
        Internal,
        sales::sales_cancel_order,
        &[Topic::Sales],
        SalesCancelOrderArgs { id: String },
        ()
    ),
    (
        sales_void_delivery,
        Internal,
        sales::sales_void_delivery,
        &[Topic::Sales],
        SalesVoidDeliveryArgs { id: String },
        ()
    ),
    (
        sales_void_invoice,
        Internal,
        sales::sales_void_invoice,
        &[Topic::Sales, Topic::Finance],
        SalesVoidInvoiceArgs { id: String },
        ()
    ),
    (
        sales_void_payment,
        Internal,
        sales::sales_void_payment,
        &[Topic::Sales, Topic::Finance],
        SalesVoidPaymentArgs { id: String },
        ()
    ),
    (
        sales_get_company,
        Internal,
        sales::sales_get_company,
        &[],
        SalesGetCompanyArgs {},
        SalesCompany
    ),
    (
        sales_save_company,
        Owner,
        sales::sales_save_company,
        &[Topic::Sales],
        SalesSaveCompanyArgs { input: kemxtri_sales::SalesCompany },
        ()
    ),
    (
        list_purchasing_documents,
        Internal,
        purchasing::list_purchasing_documents,
        &[],
        ListPurchasingDocumentsArgs { kind: kemxtri_purchasing::PurchaseKind, utc_offset_minutes: i32 },
        Vec<PurchaseSummaryDto>
    ),
    (
        related_purchasing_documents,
        Internal,
        purchasing::related_purchasing_documents,
        &[],
        RelatedPurchasingDocumentsArgs { kind: kemxtri_purchasing::PurchaseKind, id: String, utc_offset_minutes: i32 },
        Vec<PurchaseSummaryDto>
    ),
    (
        delete_purchasing_draft,
        Internal,
        purchasing::delete_purchasing_draft,
        &[Topic::Purchasing],
        DeletePurchasingDraftArgs { kind: kemxtri_purchasing::PurchaseKind, id: String },
        ()
    ),
    (
        get_purchase_order,
        Internal,
        purchasing::get_purchase_order,
        &[],
        GetPurchaseOrderArgs { id: String },
        PurchaseOrderDto
    ),
    (
        create_purchase_order,
        Internal,
        purchasing::create_purchase_order,
        &[Topic::Purchasing],
        CreatePurchaseOrderArgs { input: kemxtri_purchasing::PurchaseOrderInput, utc_offset_minutes: i32 },
        PurchaseOrderDto
    ),
    (
        save_purchase_order,
        Internal,
        purchasing::save_purchase_order,
        &[Topic::Purchasing],
        SavePurchaseOrderArgs { id: String, input: kemxtri_purchasing::PurchaseOrderInput },
        ()
    ),
    (
        send_purchase_order,
        Internal,
        purchasing::send_purchase_order,
        &[Topic::Purchasing],
        SendPurchaseOrderArgs { id: String },
        ()
    ),
    (
        cancel_purchase_order,
        Internal,
        purchasing::cancel_purchase_order,
        &[Topic::Purchasing],
        CancelPurchaseOrderArgs { id: String },
        ()
    ),
    (
        get_goods_receipt,
        Internal,
        purchasing::get_goods_receipt,
        &[],
        GetGoodsReceiptArgs { id: String },
        GoodsReceiptDto
    ),
    (
        create_goods_receipt,
        Internal,
        purchasing::create_goods_receipt,
        &[Topic::Purchasing],
        CreateGoodsReceiptArgs { order_id: String, utc_offset_minutes: i32 },
        GoodsReceiptDto
    ),
    (
        save_goods_receipt,
        Internal,
        purchasing::save_goods_receipt,
        &[Topic::Purchasing],
        SaveGoodsReceiptArgs { id: String, input: kemxtri_purchasing::GoodsReceiptInput },
        ()
    ),
    (
        receive_goods_receipt,
        Internal,
        purchasing::receive_goods_receipt,
        &[Topic::Purchasing, Topic::Inventory, Topic::Finance],
        ReceiveGoodsReceiptArgs { id: String },
        ()
    ),
    (
        void_goods_receipt,
        Internal,
        purchasing::void_goods_receipt,
        &[Topic::Purchasing, Topic::Inventory, Topic::Finance],
        VoidGoodsReceiptArgs { id: String },
        ()
    ),
    (
        get_purchase_bill,
        Internal,
        purchasing::get_purchase_bill,
        &[],
        GetPurchaseBillArgs { id: String, utc_offset_minutes: i32 },
        PurchaseBillDto
    ),
    (
        create_purchase_bill,
        Internal,
        purchasing::create_purchase_bill,
        &[Topic::Purchasing],
        CreatePurchaseBillArgs { order_id: String, utc_offset_minutes: i32 },
        PurchaseBillDto
    ),
    (
        save_purchase_bill,
        Internal,
        purchasing::save_purchase_bill,
        &[Topic::Purchasing],
        SavePurchaseBillArgs { id: String, input: kemxtri_purchasing::PurchaseBillInput },
        ()
    ),
    (
        post_purchase_bill,
        Internal,
        purchasing::post_purchase_bill,
        &[Topic::Purchasing, Topic::Finance],
        PostPurchaseBillArgs { id: String },
        ()
    ),
    (
        void_purchase_bill,
        Internal,
        purchasing::void_purchase_bill,
        &[Topic::Purchasing, Topic::Finance],
        VoidPurchaseBillArgs { id: String },
        ()
    ),
    (
        get_payment_made,
        Internal,
        purchasing::get_payment_made,
        &[],
        GetPaymentMadeArgs { id: String },
        PaymentMadeDto
    ),
    (
        record_payment_made,
        Internal,
        purchasing::record_payment_made,
        &[Topic::Purchasing, Topic::Finance],
        RecordPaymentMadeArgs { bill_id: String, input: kemxtri_purchasing::PaymentMadeInput, account_id: String, utc_offset_minutes: i32 },
        PaymentMadeDto
    ),
    (
        void_payment_made,
        Internal,
        purchasing::void_payment_made,
        &[Topic::Purchasing, Topic::Finance],
        VoidPaymentMadeArgs { id: String },
        ()
    ),
    (
        list_finance_accounts,
        Internal,
        finance::list_finance_accounts,
        &[],
        ListFinanceAccountsArgs {},
        Vec<kemxtri_finance::AccountDto>
    ),
    (
        add_finance_account,
        Owner,
        finance::add_finance_account,
        &[Topic::Finance],
        AddFinanceAccountArgs { input: kemxtri_finance::AccountInput },
        kemxtri_finance::AccountDto
    ),
    (
        update_finance_account,
        Owner,
        finance::update_finance_account,
        &[Topic::Finance],
        UpdateFinanceAccountArgs { id: String, input: kemxtri_finance::AccountInput },
        kemxtri_finance::AccountDto
    ),
    (
        set_finance_account_active,
        Owner,
        finance::set_finance_account_active,
        &[Topic::Finance],
        SetFinanceAccountActiveArgs { id: String, active: bool },
        kemxtri_finance::AccountDto
    ),
    (
        delete_finance_account,
        Owner,
        finance::delete_finance_account,
        &[Topic::Finance],
        DeleteFinanceAccountArgs { id: String },
        ()
    ),
    (
        add_finance_bank_account,
        Owner,
        finance::add_finance_bank_account,
        &[Topic::Finance],
        AddFinanceBankAccountArgs { name: String },
        kemxtri_finance::AccountDto
    ),
    (
        list_finance_entries,
        Internal,
        finance::list_finance_entries,
        &[],
        ListFinanceEntriesArgs { filter: kemxtri_finance::JournalFilter },
        Vec<kemxtri_finance::EntrySummaryDto>
    ),
    (
        get_finance_entry,
        Internal,
        finance::get_finance_entry,
        &[],
        GetFinanceEntryArgs { id: String },
        kemxtri_finance::EntryDto
    ),
    (
        finance_entry_for_source,
        Internal,
        finance::finance_entry_for_source,
        &[],
        FinanceEntryForSourceArgs { source: String, source_id: String },
        Option<kemxtri_finance::EntrySummaryDto>
    ),
    (
        post_inventory_opening,
        Owner,
        finance::post_inventory_opening,
        &[Topic::Finance, Topic::Inventory],
        PostInventoryOpeningArgs { utc_offset_minutes: i32 },
        Option<String>
    ),
    (
        create_finance_entry,
        Internal,
        finance::create_finance_entry,
        &[Topic::Finance],
        CreateFinanceEntryArgs { date: String, utc_offset_minutes: i32 },
        kemxtri_finance::EntrySummaryDto
    ),
    (
        save_finance_entry,
        Internal,
        finance::save_finance_entry,
        &[Topic::Finance],
        SaveFinanceEntryArgs { id: String, input: kemxtri_finance::JournalInput },
        ()
    ),
    (
        delete_finance_entry,
        Internal,
        finance::delete_finance_entry,
        &[Topic::Finance],
        DeleteFinanceEntryArgs { id: String },
        ()
    ),
    (
        post_finance_entry,
        Internal,
        finance::post_finance_entry,
        &[Topic::Finance],
        PostFinanceEntryArgs { id: String, input: kemxtri_finance::JournalInput },
        ()
    ),
    (
        reverse_finance_entry,
        Internal,
        finance::reverse_finance_entry,
        &[Topic::Finance],
        ReverseFinanceEntryArgs { id: String, date: String, utc_offset_minutes: i32 },
        String
    ),
    (
        list_finance_cash_bank_accounts,
        Internal,
        finance::list_finance_cash_bank_accounts,
        &[],
        ListFinanceCashBankAccountsArgs {},
        Vec<kemxtri_finance::CashBankAccountDto>
    ),
    (
        set_finance_opening_balance,
        Owner,
        finance::set_finance_opening_balance,
        &[Topic::Finance],
        SetFinanceOpeningBalanceArgs { id: String, date: String, amount_sen: String, utc_offset_minutes: i32 },
        String
    ),
    (
        list_finance_transfers,
        Internal,
        finance::list_finance_transfers,
        &[],
        ListFinanceTransfersArgs {},
        Vec<kemxtri_finance::TransferDto>
    ),
    (
        create_finance_transfer,
        Internal,
        finance::create_finance_transfer,
        &[Topic::Finance],
        CreateFinanceTransferArgs { input: kemxtri_finance::TransferInput, utc_offset_minutes: i32 },
        kemxtri_finance::TransferDto
    ),
    (
        void_finance_transfer,
        Internal,
        finance::void_finance_transfer,
        &[Topic::Finance],
        VoidFinanceTransferArgs { id: String, date: String, utc_offset_minutes: i32 },
        ()
    ),
    (
        get_finance_statement,
        Internal,
        finance::get_finance_statement,
        &[],
        GetFinanceStatementArgs { account_id: String, dates: kemxtri_finance::DateRange },
        kemxtri_finance::StatementDto
    ),
    (
        list_finance_expenses,
        Internal,
        finance::list_finance_expenses,
        &[],
        ListFinanceExpensesArgs {},
        Vec<kemxtri_finance::ExpenseDto>
    ),
    (
        get_finance_expense,
        Internal,
        finance::get_finance_expense,
        &[],
        GetFinanceExpenseArgs { id: String },
        kemxtri_finance::ExpenseDto
    ),
    (
        create_finance_expense,
        Internal,
        finance::create_finance_expense,
        &[Topic::Finance],
        CreateFinanceExpenseArgs { date: String, utc_offset_minutes: i32 },
        kemxtri_finance::ExpenseDto
    ),
    (
        save_finance_expense,
        Internal,
        finance::save_finance_expense,
        &[Topic::Finance],
        SaveFinanceExpenseArgs { id: String, input: kemxtri_finance::ExpenseInput, supplier_id: Option<String> },
        ()
    ),
    (
        delete_finance_expense,
        Internal,
        finance::delete_finance_expense,
        &[Topic::Finance],
        DeleteFinanceExpenseArgs { id: String },
        ()
    ),
    (
        post_finance_expense,
        Internal,
        finance::post_finance_expense,
        &[Topic::Finance],
        PostFinanceExpenseArgs { id: String, input: kemxtri_finance::ExpenseInput, supplier_id: Option<String>, utc_offset_minutes: i32 },
        String
    ),
    (
        void_finance_expense,
        Internal,
        finance::void_finance_expense,
        &[Topic::Finance],
        VoidFinanceExpenseArgs { id: String, date: String, utc_offset_minutes: i32 },
        ()
    ),
    (
        sales_report,
        Internal,
        reports::sales_report,
        &[],
        SalesReportArgs { from: String, to: String, utc_offset_minutes: i32 },
        crate::services::reports::sales::SalesReportDto
    ),
    (
        purchasing_report,
        Internal,
        reports::purchasing_report,
        &[],
        PurchasingReportArgs { from: String, to: String, utc_offset_minutes: i32 },
        crate::services::reports::purchasing::PurchasingReportDto
    ),
    (
        stock_report,
        Internal,
        reports::stock_report,
        &[],
        StockReportArgs { from: String, to: String, utc_offset_minutes: i32 },
        crate::services::reports::stock::StockReportDto
    ),
    (
        profit_loss_report,
        Internal,
        reports::profit_loss_report,
        &[],
        ProfitLossReportArgs { from: String, to: String },
        crate::services::reports::financial::ProfitLossReportDto
    ),
    (
        balance_sheet_report,
        Internal,
        reports::balance_sheet_report,
        &[],
        BalanceSheetReportArgs { as_of: String },
        crate::services::reports::financial::BalanceSheetReportDto
    ),
    (
        dashboard_overview,
        Internal,
        dashboard::dashboard_overview,
        &[],
        DashboardOverviewArgs { utc_offset_minutes: i32 },
        crate::services::dashboard::DashboardOverview
    ),
    (
        organizer_price_draft,
        Internal,
        organizer::organizer_price_draft,
        &[],
        OrganizerPriceDraftArgs {},
        crate::services::organizer::OrganizerPriceDraftDto
    ),
    (
        save_organizer_price_draft,
        Internal,
        organizer::save_organizer_price_draft,
        &[Topic::Organizer],
        SaveOrganizerPriceDraftArgs { table: kemxtri_organizer_core::price::PriceTable, expected_revision: Option<f64> },
        ()
    ),
    (
        publish_organizer_prices,
        Owner,
        organizer::publish_organizer_prices,
        &[Topic::Organizer],
        PublishOrganizerPricesArgs { table: kemxtri_organizer_core::price::PriceTable, expected_revision: Option<f64> },
        u32
    ),
    (
        list_studio_projects,
        Internal,
        studio::list_studio_projects,
        &[],
        ListStudioProjectsArgs {},
        Vec<studio::StudioProjectDto>
    ),
    (
        list_studio_wristbands,
        Internal,
        studio::list_studio_wristbands,
        &[],
        ListStudioWristbandsArgs { project_id: Option<String> },
        Vec<studio::StudioWristbandDto>
    ),
    (
        backups_list,
        Owner,
        backups::backups_list,
        &[],
        BackupsListArgs {},
        Vec<crate::backups::BackupDto>
    ),
    (
        files_since,
        Owner,
        backups::files_since,
        &[],
        FilesSinceArgs { after: Option<String> },
        crate::backups::FilesPageDto
    ),
    (
        list_users,
        Owner,
        users::list_users,
        &[],
        ListUsersArgs {},
        Vec<crate::services::users::UserDto>
    ),
    (
        invite_user,
        Owner,
        users::invite_user,
        &[Topic::Users],
        InviteUserArgs { email: String, name: String, role: Role },
        crate::services::users::UserDto
    ),
    (
        set_user_role,
        Owner,
        users::set_user_role,
        &[Topic::Users],
        SetUserRoleArgs { id: String, role: Role },
        crate::services::users::UserDto
    ),
    (
        set_user_disabled,
        Owner,
        users::set_user_disabled,
        &[Topic::Users],
        SetUserDisabledArgs { id: String, disabled: bool },
        crate::services::users::UserDto
    ),
    (
        studio_project_facts,
        Internal,
        studio::studio_project_facts,
        &[Topic::Studio],
        StudioProjectFactsArgs { id: String, name: String, customer_id: Option<String>, sales_order_id: Option<String>, status: String },
        ()
    ),
    (
        studio_wristband_facts,
        Internal,
        studio::studio_wristband_facts,
        &[Topic::Studio, Topic::Inventory],
        StudioWristbandFactsArgs {
            id: String,
            project_id: String,
            name: String,
            material: String,
            quantity: u32,
            printed_last_row: Option<u32>,
            export_locked: bool,
            status: String,
            issued_codes: u32,
            export_runs: Vec<ExportRunFactsInput>
        },
        ()
    ),
    (
        studio_delete_facts,
        Internal,
        studio::studio_delete_facts,
        &[Topic::Studio, Topic::Inventory],
        StudioDeleteFactsArgs { wristband_id: Option<String>, project_id: Option<String> },
        ()
    ),
    (
        production_take,
        Internal,
        studio::production_take,
        &[Topic::Studio, Topic::Inventory, Topic::Finance],
        ProductionTakeArgs { wristband_id: String, material: String, sheets: u32, reference: String, run_key: String },
        studio::ProductionTakenDto
    ),
    (
        production_return,
        Internal,
        studio::production_return,
        &[Topic::Studio, Topic::Inventory, Topic::Finance],
        ProductionReturnArgs { run_key: String },
        ()
    ),
    (
        production_event,
        Internal,
        studio::production_event,
        &[Topic::Studio, Topic::Inventory, Topic::Finance],
        ProductionEventArgs {
            wristband_id: String,
            material: String,
            sheets: u32,
            reference: String,
            run_key: String,
            printed_at_ms: f64
        },
        studio::ProductionEventDto
    ),
    (
        studio_reservations,
        Internal,
        studio::studio_reservations,
        &[],
        StudioReservationsArgs { wristband_ids: Vec<String> },
        Vec<studio::StudioReservationDto>
    ),
    (
        studio_held_production,
        Internal,
        studio::studio_held_production,
        &[],
        StudioHeldProductionArgs {},
        Vec<studio::HeldRunDto>
    ),
    (
        studio_book_held,
        Owner,
        studio::studio_book_held,
        &[Topic::Studio, Topic::Inventory, Topic::Finance],
        StudioBookHeldArgs { run_key: String },
        ()
    ),
    (
        codes_register,
        Internal,
        studio::codes_register,
        &[Topic::Studio],
        CodesRegisterArgs { wristband_id: String, project_id: String, source: String, codes: Vec<String> },
        studio::CodesTakenDto
    ),
    (
        codes_reserve_range,
        Internal,
        studio::codes_reserve_range,
        &[Topic::Studio],
        CodesReserveRangeArgs { wristband_id: String, project_id: String, codes: Vec<String> },
        ()
    ),
    (
        codes_retire,
        Internal,
        studio::codes_retire,
        &[Topic::Studio],
        CodesRetireArgs { wristband_id: String, codes: Option<Vec<String>> },
        ()
    ),
    (
        codes_search,
        Internal,
        studio::codes_search,
        &[],
        CodesSearchArgs { needle: String, limit: u32 },
        studio::CodeSearchDto
    ),
    (
        codes_counts,
        Internal,
        studio::codes_counts,
        &[],
        CodesCountsArgs {},
        studio::CodeCountsDto
    ),
    (
        studio_list_projects,
        Internal,
        studio::studio_list_projects,
        &[],
        StudioListProjectsArgs {},
        Vec<studio::StudioSharedProjectDto>
    ),
    (
        studio_checkout,
        Internal,
        studio::studio_checkout,
        &[Topic::Studio],
        StudioCheckoutArgs { project_id: String, device_name: String },
        studio::StudioCheckoutDto
    ),
    (
        studio_release,
        Internal,
        studio::studio_release,
        &[Topic::Studio],
        StudioReleaseArgs { project_id: String },
        ()
    ),
    (
        studio_break_lock,
        Owner,
        studio::studio_break_lock,
        &[Topic::Studio],
        StudioBreakLockArgs { project_id: String },
        ()
    ),
];
