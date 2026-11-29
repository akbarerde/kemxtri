//! Accounts for document events on the caller's transaction.

use kemxtri_finance::{AccountRole, Finance, FinanceError, PostingLine};
use kemxtri_inventory::{Inventory, MovementPosted, OpnamePosted, SheetsTaken};
use kemxtri_kernel::clock::{Clock, SystemClock};
use kemxtri_purchasing::{PurchaseStatus, Purchasing, ReceiptStockMoves};
use kemxtri_sales::Sales;
use rusqlite::Connection;

use crate::{error::CommandError, startup::local_now};

const SALES_INVOICE: &str = "sales_invoice";
const SALES_PAYMENT: &str = "sales_payment";
const GOODS_RECEIPT: &str = "goods_receipt";
const PURCHASE_BILL: &str = "purchase_bill";
const PURCHASE_CLOSE: &str = "purchase_close";
const PURCHASE_PAYMENT: &str = "purchase_payment";
const PRODUCTION: &str = "production";
const STOCK_MOVEMENT: &str = "stock_movement";
const STOCK_OPNAME: &str = "stock_opname";
const INVENTORY_OPENING: &str = "inventory_opening";

fn local_offset() -> i32 {
    local_now().offset().whole_minutes().into()
}

fn local_finance(conn: &Connection) -> Finance<'_> {
    Finance::new(conn, &SystemClock, local_offset())
}

fn reverse(conn: &Connection, source: &str, id: &str) -> Result<(), CommandError> {
    let now = local_now();
    let finance = Finance::new(conn, &SystemClock, now.offset().whole_minutes().into());
    if let Some(entry) = finance.entry_for_source(source, id)? {
        let today = now.date().to_string();
        finance.reverse_source(source, id, today.as_str().max(&entry.date))?;
    }
    Ok(())
}

fn debit(finance: &Finance<'_>, role: AccountRole, sen: i64) -> Result<PostingLine, FinanceError> {
    Ok(PostingLine::debit(finance.account_for_role(role)?, sen))
}

fn credit(finance: &Finance<'_>, role: AccountRole, sen: i64) -> Result<PostingLine, FinanceError> {
    Ok(PostingLine::credit(finance.account_for_role(role)?, sen))
}

/// Positive increases the first account's net debits.
fn paired(
    first: String,
    second: String,
    net_debit: i128,
) -> Result<[PostingLine; 2], FinanceError> {
    let amount = i64::try_from(net_debit.abs()).map_err(|_| FinanceError::Invalid {
        field: "amountSen",
        message: kemxtri_kernel::message::Message::new("error.finance.moneyOverflow"),
    })?;
    let (dr, cr) = if net_debit > 0 {
        (first, second)
    } else {
        (second, first)
    };
    Ok([
        PostingLine::debit(dr, amount),
        PostingLine::credit(cr, amount),
    ])
}

pub fn invoice_issued(conn: &Connection, invoice_id: &str) -> Result<(), CommandError> {
    let invoice = Sales::new(conn, &SystemClock).invoice_amounts(invoice_id)?;
    if invoice.total_sen == 0 {
        return Ok(());
    }
    let finance = local_finance(conn);
    let mut lines = vec![
        debit(&finance, AccountRole::Receivable, invoice.total_sen)?,
        credit(&finance, AccountRole::Sales, invoice.subtotal_sen)?,
    ];
    if invoice.tax_sen > 0 {
        lines.push(credit(&finance, AccountRole::VatOut, invoice.tax_sen)?);
    }
    let memo = format!("{} · {}", invoice.number, invoice.customer_name);
    finance.post_entry(SALES_INVOICE, invoice_id, &invoice.date, &memo, &lines)?;
    Ok(())
}

pub fn invoice_voided(conn: &Connection, invoice_id: &str) -> Result<(), CommandError> {
    reverse(conn, SALES_INVOICE, invoice_id)
}

pub fn payment_received(
    conn: &Connection,
    payment_id: &str,
    account_id: &str,
    offset: i32,
) -> Result<(), CommandError> {
    let payment = Sales::new(conn, &SystemClock).payment_posting(payment_id)?;
    let finance = Finance::new(conn, &SystemClock, offset);
    let account = finance.postable_cash_account(account_id)?;
    let lines = [
        PostingLine::debit(account, payment.amount_sen),
        credit(&finance, AccountRole::Receivable, payment.amount_sen)?,
    ];
    let memo = format!(
        "{} · {} · {}",
        payment.number, payment.invoice_number, payment.customer_name
    );
    finance.post_entry(SALES_PAYMENT, payment_id, &payment.date, &memo, &lines)?;
    Ok(())
}

pub fn payment_received_voided(conn: &Connection, payment_id: &str) -> Result<(), CommandError> {
    reverse(conn, SALES_PAYMENT, payment_id)
}

pub fn receipt_received(
    conn: &Connection,
    receipt_id: &str,
    moves: &ReceiptStockMoves,
) -> Result<(), CommandError> {
    let receipt = Purchasing::new(conn, &SystemClock).receipt_posting(receipt_id)?;
    let value: i128 = moves
        .lines
        .iter()
        .map(|line| i128::from(line.value_sen))
        .sum();
    if value != 0 {
        let finance = local_finance(conn);
        let lines = paired(
            finance.account_for_role(AccountRole::Inventory)?,
            finance.account_for_role(AccountRole::UnbilledPayable)?,
            value,
        )?;
        let source_id = format!("{}:{receipt_id}", receipt.order_id);
        let memo = format!("{} · {}", receipt.number, receipt.supplier_name);
        finance.post_entry(GOODS_RECEIPT, &source_id, &receipt.date, &memo, &lines)?;
    }
    close_residual(conn, &receipt.order_id, &receipt.date)
}

pub fn receipt_voided(conn: &Connection, receipt_id: &str) -> Result<(), CommandError> {
    let receipt = Purchasing::new(conn, &SystemClock).receipt_posting(receipt_id)?;
    reverse(
        conn,
        GOODS_RECEIPT,
        &format!("{}:{receipt_id}", receipt.order_id),
    )?;
    close_residual(conn, &receipt.order_id, &receipt.date)
}

pub fn bill_posted(conn: &Connection, bill_id: &str) -> Result<(), CommandError> {
    let bill = Purchasing::new(conn, &SystemClock).bill_posting(bill_id)?;
    if bill.total_sen != 0 {
        let finance = local_finance(conn);
        let mut lines = vec![
            debit(&finance, AccountRole::UnbilledPayable, bill.subtotal_sen)?,
            credit(&finance, AccountRole::Payable, bill.total_sen)?,
        ];
        if bill.tax_sen > 0 {
            lines.push(debit(&finance, AccountRole::VatIn, bill.tax_sen)?);
        }
        let source_id = format!("{}:{bill_id}", bill.order_id);
        let memo = format!("{} · {}", bill.number, bill.supplier_name);
        finance.post_entry(PURCHASE_BILL, &source_id, &bill.date, &memo, &lines)?;
    }
    close_residual(conn, &bill.order_id, &bill.date)
}

pub fn bill_voided(conn: &Connection, bill_id: &str) -> Result<(), CommandError> {
    let bill = Purchasing::new(conn, &SystemClock).bill_posting(bill_id)?;
    reverse(conn, PURCHASE_BILL, &format!("{}:{bill_id}", bill.order_id))?;
    close_residual(conn, &bill.order_id, &bill.date)
}

fn close_residual(conn: &Connection, order_id: &str, date: &str) -> Result<(), CommandError> {
    let purchasing = Purchasing::new(conn, &SystemClock);
    if purchasing.order_status(order_id)? != PurchaseStatus::Closed {
        return Ok(());
    }
    let finance = local_finance(conn);
    let unbilled = finance.account_for_role(AccountRole::UnbilledPayable)?;
    let balance = finance.sources_balance(
        &unbilled,
        &[GOODS_RECEIPT, PURCHASE_BILL, PURCHASE_CLOSE],
        &format!("{order_id}:"),
    )?;
    if balance == 0 {
        return Ok(());
    }
    let lines = paired(
        unbilled,
        finance.account_for_role(AccountRole::Cogs)?,
        -i128::from(balance),
    )?;
    let order = purchasing.get_order(order_id)?.summary;
    let memo = format!("{} · {}", order.number, order.supplier.name);
    let id = timed_source_id(&finance, PURCHASE_CLOSE, &format!("{order_id}:close:"))?;
    finance.post_entry(PURCHASE_CLOSE, &id, date, &memo, &lines)?;
    Ok(())
}

pub fn payment_made(
    conn: &Connection,
    payment_id: &str,
    account_id: &str,
    offset: i32,
) -> Result<(), CommandError> {
    let payment = Purchasing::new(conn, &SystemClock).payment_posting(payment_id)?;
    let finance = Finance::new(conn, &SystemClock, offset);
    let account = finance.postable_cash_account(account_id)?;
    let lines = [
        debit(&finance, AccountRole::Payable, payment.amount_sen)?,
        PostingLine::credit(account, payment.amount_sen),
    ];
    let memo = format!(
        "{} · {} · {}",
        payment.number, payment.bill_number, payment.supplier_name
    );
    finance.post_entry(PURCHASE_PAYMENT, payment_id, &payment.date, &memo, &lines)?;
    Ok(())
}

pub fn payment_made_voided(conn: &Connection, payment_id: &str) -> Result<(), CommandError> {
    reverse(conn, PURCHASE_PAYMENT, payment_id)
}

pub fn production(conn: &Connection, taken: &SheetsTaken, memo: &str) -> Result<(), CommandError> {
    stock_adjustment(
        conn,
        PRODUCTION,
        taken.movement_id(),
        -taken.value_sen(),
        memo,
    )
}

pub fn production_returned(conn: &Connection, taken: &SheetsTaken) -> Result<(), CommandError> {
    reverse(conn, PRODUCTION, taken.movement_id())
}

pub fn stock_moved(
    conn: &Connection,
    moved: &MovementPosted,
    memo: &str,
) -> Result<(), CommandError> {
    stock_adjustment(conn, STOCK_MOVEMENT, &moved.id, moved.value_sen, memo)
}

pub fn opname_posted(
    conn: &Connection,
    opname_id: &str,
    posted: &OpnamePosted,
) -> Result<(), CommandError> {
    stock_adjustment(
        conn,
        STOCK_OPNAME,
        opname_id,
        posted.net_value_sen,
        &posted.number,
    )
}

fn stock_adjustment(
    conn: &Connection,
    source: &str,
    source_id: &str,
    value_sen: i64,
    memo: &str,
) -> Result<(), CommandError> {
    if value_sen == 0 {
        return Ok(());
    }
    let now = local_now();
    let finance = Finance::new(conn, &SystemClock, now.offset().whole_minutes().into());
    let lines = paired(
        finance.account_for_role(AccountRole::Inventory)?,
        finance.account_for_role(AccountRole::Cogs)?,
        i128::from(value_sen),
    )?;
    finance.post_entry(source, source_id, &now.date().to_string(), memo, &lines)?;
    Ok(())
}

pub fn inventory_opening(
    conn: &Connection,
    date: &str,
    offset: i32,
) -> Result<Option<String>, CommandError> {
    let finance = Finance::new(conn, &SystemClock, offset);
    let account = finance.account_for_role(AccountRole::Inventory)?;
    let stock = i128::from(Inventory::new(conn, &SystemClock).stock_value_sen()?);
    let difference = stock - finance.account_net_debits(&account)?;
    if difference == 0 {
        return Ok(None);
    }
    let lines = paired(
        account,
        finance.account_for_role(AccountRole::OpeningBalance)?,
        difference,
    )?;
    let id = timed_source_id(&finance, INVENTORY_OPENING, "")?;
    Ok(Some(finance.post_entry(
        INVENTORY_OPENING,
        &id,
        date,
        "",
        &lines,
    )?))
}

fn timed_source_id(
    finance: &Finance<'_>,
    source: &str,
    prefix: &str,
) -> Result<String, FinanceError> {
    let mut millis = SystemClock.now_unix_ms();
    loop {
        let id = format!("{prefix}{millis}");
        if !finance.has_source_entry(source, &id)? {
            return Ok(id);
        }
        millis += 1;
    }
}
