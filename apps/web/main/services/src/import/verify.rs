//! The verification report: today's figures from the SQLite copy compared
//! with the same figures from PostgreSQL, line by line.
//!
//! The old side is computed with SQL on the copy's tables. The new side uses
//! the server's own code wherever a figure has one (the Reports page's
//! builders, the module facades), so a port that reads data differently from
//! the old app shows up as a difference. Any line that is not equal stops the
//! import.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use kemxtri_inventory::Inventory;
use kemxtri_kernel::clock::SystemClock;
use kemxtri_postgres::{Audit, Tx};
use kemxtri_project_file::{self as project_file};
use kemxtri_purchasing::Purchasing;
use kemxtri_sales::Sales;
use rusqlite::Connection;
use serde::Serialize;
use serde_json::Value;
use time::{Date, Month, UtcOffset};

use super::{ImportError, Skipped, studio};
use crate::services::reports::{Period, financial, purchasing, sales, stock};

#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub check: String,
    pub old: String,
    pub new: String,
    pub equal: bool,
}

/// What `verify` needs to know about the run.
pub(super) struct Context<'a> {
    pub modules: &'a [&'static str],
    pub studio: Option<&'a studio::Plan>,
    pub files_dir: &'a Path,
    /// The last month of the twelve the reports are compared for.
    pub today: Date,
}

impl Context<'_> {
    fn has(&self, module: &str) -> bool {
        self.modules.contains(&module)
    }
}

/// One table copied as is: SQLite name, PostgreSQL name, module.
const COUNTS: &[(&str, &str, &str)] = &[
    ("partners_partners", "partners.partners", "partners"),
    ("inventory_categories", "inventory.categories", "inventory"),
    ("inventory_items", "inventory.items", "inventory"),
    (
        "inventory_stock_movements",
        "inventory.stock_movements",
        "inventory",
    ),
    ("inventory_opnames", "inventory.opnames", "inventory"),
    (
        "inventory_opname_lines",
        "inventory.opname_lines",
        "inventory",
    ),
    ("sales_quotations", "sales.quotations", "sales"),
    ("sales_quotation_lines", "sales.quotation_lines", "sales"),
    ("sales_orders", "sales.orders", "sales"),
    ("sales_order_lines", "sales.order_lines", "sales"),
    ("sales_deliveries", "sales.deliveries", "sales"),
    ("sales_delivery_lines", "sales.delivery_lines", "sales"),
    ("sales_invoices", "sales.invoices", "sales"),
    ("sales_invoice_lines", "sales.invoice_lines", "sales"),
    ("sales_payments", "sales.payments", "sales"),
    ("sales_number_sequences", "sales.number_sequences", "sales"),
    ("sales_company", "sales.company", "sales"),
    ("purchasing_orders", "purchasing.orders", "purchasing"),
    (
        "purchasing_order_lines",
        "purchasing.order_lines",
        "purchasing",
    ),
    ("purchasing_receipts", "purchasing.receipts", "purchasing"),
    (
        "purchasing_receipt_lines",
        "purchasing.receipt_lines",
        "purchasing",
    ),
    ("purchasing_bills", "purchasing.bills", "purchasing"),
    (
        "purchasing_bill_lines",
        "purchasing.bill_lines",
        "purchasing",
    ),
    ("purchasing_payments", "purchasing.payments", "purchasing"),
    ("finance_accounts", "finance.accounts", "finance"),
    ("finance_entries", "finance.entries", "finance"),
    ("finance_entry_lines", "finance.entry_lines", "finance"),
    ("finance_transfers", "finance.transfers", "finance"),
    ("finance_expenses", "finance.expenses", "finance"),
    ("portal_price_tables", "organizer.price_tables", "organizer"),
    ("projects_projects", "studio.projects", "studio"),
    ("projects_wristbands", "studio.wristbands", "studio"),
];

/// Tables of the copy that are not imported as rows, with the reason. Every
/// other table of the copy must be one of `COUNTS`, a Studio table (carried
/// by the bundles) or a line here, or the report says so.
const NOT_IMPORTED: &[(&str, &str)] = &[
    ("schema_migrations", "the old app's migration log"),
    ("sqlite_sequence", "SQLite's own bookkeeping"),
    ("portal_outbox", "the retired Console sync queue"),
    ("portal_settings", "the retired Console sync device token"),
    ("system_settings", "the old app's local settings"),
];
// These have dedicated comparisons instead of a one-to-one table copy.
const REBUILT: &[&str] = &[
    "inventory_reservations",
    "dataset_issued_codes",
    "export_runs",
];

/// A document table: its rows are grouped by status and series.
struct Doc {
    label: &'static str,
    old: &'static str,
    new: &'static str,
    module: &'static str,
    deleted: bool,
    /// The money column summed, when the table has one.
    amount: Option<&'static str>,
}

const DOCS: &[Doc] = &[
    Doc {
        label: "sales quotations",
        old: "sales_quotations",
        new: "sales.quotations",
        module: "sales",
        deleted: false,
        amount: Some("total_sen"),
    },
    Doc {
        label: "sales orders",
        old: "sales_orders",
        new: "sales.orders",
        module: "sales",
        deleted: false,
        amount: Some("total_sen"),
    },
    Doc {
        label: "sales deliveries",
        old: "sales_deliveries",
        new: "sales.deliveries",
        module: "sales",
        deleted: false,
        amount: Some("total_sen"),
    },
    Doc {
        label: "sales invoices",
        old: "sales_invoices",
        new: "sales.invoices",
        module: "sales",
        deleted: false,
        amount: Some("total_sen"),
    },
    Doc {
        label: "sales payments",
        old: "sales_payments",
        new: "sales.payments",
        module: "sales",
        deleted: false,
        amount: Some("amount_sen"),
    },
    Doc {
        label: "purchase orders",
        old: "purchasing_orders",
        new: "purchasing.orders",
        module: "purchasing",
        deleted: true,
        amount: Some("total_sen"),
    },
    Doc {
        label: "purchase receipts",
        old: "purchasing_receipts",
        new: "purchasing.receipts",
        module: "purchasing",
        deleted: true,
        amount: None,
    },
    Doc {
        label: "purchase bills",
        old: "purchasing_bills",
        new: "purchasing.bills",
        module: "purchasing",
        deleted: true,
        amount: Some("total_sen"),
    },
    Doc {
        label: "purchase payments",
        old: "purchasing_payments",
        new: "purchasing.payments",
        module: "purchasing",
        deleted: true,
        amount: Some("total_sen"),
    },
    Doc {
        label: "journal entries",
        old: "finance_entries",
        new: "finance.entries",
        module: "finance",
        deleted: true,
        amount: None,
    },
    Doc {
        label: "expenses",
        old: "finance_expenses",
        new: "finance.expenses",
        module: "finance",
        deleted: true,
        amount: Some("amount_sen"),
    },
    Doc {
        label: "transfers",
        old: "finance_transfers",
        new: "finance.transfers",
        module: "finance",
        deleted: false,
        amount: Some("amount_sen"),
    },
];

type Pairs = BTreeMap<String, String>;

fn old_pairs(src: &Connection, sql: &str) -> Result<Pairs, ImportError> {
    let mut statement = src.prepare(sql)?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, Option<String>>(0)?.unwrap_or_default(),
            row.get::<_, Option<String>>(1)?.unwrap_or_default(),
        ))
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

fn new_pairs(tx: &Tx<'_>, sql: &str) -> Result<Pairs, ImportError> {
    let mut pairs = Pairs::new();
    for row in tx.query(sql, &[])? {
        pairs.insert(
            row.try_get::<_, Option<String>>(0)?.unwrap_or_default(),
            row.try_get::<_, Option<String>>(1)?.unwrap_or_default(),
        );
    }
    Ok(pairs)
}

fn compare(lines: &mut Vec<Line>, check: &str, old: &Pairs, new: &Pairs) {
    let keys: BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    for key in keys {
        let missing = "—".to_owned();
        let (a, b) = (
            old.get(key).unwrap_or(&missing),
            new.get(key).unwrap_or(&missing),
        );
        lines.push(Line {
            check: format!("{check} [{key}]"),
            old: a.clone(),
            new: b.clone(),
            equal: a == b,
        });
    }
}

fn scalar(lines: &mut Vec<Line>, check: impl Into<String>, old: impl ToString, new: impl ToString) {
    let (old, new) = (old.to_string(), new.to_string());
    lines.push(Line {
        check: check.into(),
        equal: old == new,
        old,
        new,
    });
}

/// The same grouped query on both sides; `{t}` is the table.
fn grouped(
    lines: &mut Vec<Line>,
    src: &Connection,
    tx: &Tx<'_>,
    check: &str,
    tables: (&str, &str),
    template: &str,
) -> Result<(), ImportError> {
    let old = old_pairs(src, &template.replace("{t}", tables.0))?;
    let new = new_pairs(tx, &template.replace("{t}", tables.1))?;
    compare(lines, check, &old, &new);
    Ok(())
}

fn count_old(src: &Connection, sql: &str) -> Result<i64, ImportError> {
    Ok(src.query_row(sql, [], |row| row.get(0))?)
}

fn count_new(tx: &Tx<'_>, sql: &str) -> Result<i64, ImportError> {
    Ok(tx.query_one(sql, &[])?.try_get(0)?)
}

/// Compares the copy with what the transaction wrote.
pub(super) fn verify(
    src: &Connection,
    tx: &Tx<'_>,
    context: &Context<'_>,
) -> Result<(Vec<Line>, Vec<Skipped>), ImportError> {
    let mut lines = Vec::new();
    let mut skipped = Vec::new();

    // Row counts per table.
    for (old, new, module) in COUNTS {
        if !context.has(module) {
            continue;
        }
        scalar(
            &mut lines,
            format!("rows {new}"),
            count_old(src, &format!("SELECT COUNT(*) FROM {old}"))?,
            count_new(tx, &format!("SELECT COUNT(*) FROM {new}"))?,
        );
    }

    if context.has("partners") {
        grouped(
            &mut lines,
            src,
            tx,
            "partners by kind and active",
            ("partners_partners", "partners.partners"),
            "SELECT CAST(kind AS TEXT) || '/' || CAST(CASE WHEN active THEN 1 ELSE 0 END AS TEXT),
                    CAST(COUNT(*) AS TEXT) FROM {t} GROUP BY 1",
        )?;
    }

    if context.has("inventory") {
        let old = old_pairs(
            src,
            "SELECT CAST(i.code AS TEXT) || ' ' || i.name,
                    CAST(COALESCE((SELECT m.balance_after_milli FROM inventory_stock_movements m
                                   WHERE m.item_id = i.id ORDER BY m.id DESC LIMIT 1), 0) AS TEXT)
                    || ' / ' ||
                    CAST(COALESCE((SELECT m.value_after_sen FROM inventory_stock_movements m
                                   WHERE m.item_id = i.id ORDER BY m.id DESC LIMIT 1), 0) AS TEXT)
             FROM inventory_items i",
        )?;
        let new = new_pairs(
            tx,
            "SELECT CAST(i.code AS TEXT) || ' ' || i.name,
                    CAST(COALESCE((SELECT m.balance_after_milli FROM inventory.stock_movements m
                                   WHERE m.item_id = i.id ORDER BY m.id DESC LIMIT 1), 0) AS TEXT)
                    || ' / ' ||
                    CAST(COALESCE((SELECT m.value_after_sen FROM inventory.stock_movements m
                                   WHERE m.item_id = i.id ORDER BY m.id DESC LIMIT 1), 0) AS TEXT)
             FROM inventory.items i",
        )?;
        compare(
            &mut lines,
            "stock on hand (milli / value sen) per item",
            &old,
            &new,
        );
        let audit = Audit::new("verify", 0);
        let inventory = Inventory::new(tx, &SystemClock, &audit);
        scalar(
            &mut lines,
            "total stock value (sen)",
            count_old(
                src,
                "SELECT COALESCE(SUM((SELECT m.value_after_sen FROM inventory_stock_movements m
                                      WHERE m.item_id = i.id ORDER BY m.id DESC LIMIT 1)), 0)
                 FROM inventory_items i",
            )?,
            inventory
                .stock_value_sen()
                .map_err(|e| ImportError::Refused(e.to_string()))?,
        );
        // Reservations are rebuilt from the wristbands, not copied, so they
        // can only be compared when the studio directory came along.
        let old = old_pairs(
            src,
            "SELECT CAST(wristband_id AS TEXT),
                    CAST(item_id AS TEXT) || ' / ' || CAST(qty_milli AS TEXT)
             FROM inventory_reservations",
        )?;
        if context.has("studio") {
            let new = new_pairs(
                tx,
                "SELECT CAST(wristband_id AS TEXT),
                        CAST(item_id AS TEXT) || ' / ' || CAST(qty_milli AS TEXT)
                 FROM inventory.reservations",
            )?;
            compare(
                &mut lines,
                "open reservations per wristband (item / milli)",
                &old,
                &new,
            );
        } else {
            skipped.push(Skipped {
                what: "inventory_reservations (not compared)".into(),
                rows: old.len() as u64,
                reason: "they are rebuilt from the studio directory, which this run did not import"
                    .into(),
            });
        }
    }

    for doc in DOCS.iter().filter(|doc| context.has(doc.module)) {
        let deleted = if doc.deleted {
            " || '/deleted=' || CAST(CASE WHEN deleted THEN 1 ELSE 0 END AS TEXT)"
        } else {
            ""
        };
        let amount = doc.amount.map_or_else(String::new, |column| {
            format!(" || '/' || CAST(COALESCE(SUM({column}), 0) AS TEXT)")
        });
        let template = format!(
            "SELECT CAST(status AS TEXT) || '/' || rtrim(number, '0123456789'){deleted},
                    CAST(COUNT(*) AS TEXT){amount}
             FROM {{t}} GROUP BY 1"
        );
        grouped(
            &mut lines,
            src,
            tx,
            &format!("{} by status and series (count/total)", doc.label),
            (doc.old, doc.new),
            &template,
        )?;
    }

    if context.has("finance") {
        grouped(
            &mut lines,
            src,
            tx,
            "trial balance per account (debit/credit sen)",
            (
                "finance_entry_lines l JOIN finance_entries e ON e.id = l.entry_id
                 JOIN finance_accounts a ON a.id = l.account_id",
                "finance.entry_lines l JOIN finance.entries e ON e.id = l.entry_id
                 JOIN finance.accounts a ON a.id = l.account_id",
            ),
            "SELECT CAST(a.code AS TEXT) || ' ' || a.name,
                    CAST(SUM(l.debit_sen) AS TEXT) || '/' || CAST(SUM(l.credit_sen) AS TEXT)
             FROM {t} WHERE e.status IN ('posted', 'reversed') GROUP BY 1",
        )?;
    }

    if context.has("codes") {
        let ranked = "SELECT status FROM (SELECT code, status, ROW_NUMBER() OVER (
                        PARTITION BY code ORDER BY (status = 'active') DESC,
                                 issued_at_ms DESC, wristband_id) AS n
                      FROM dataset_issued_codes) WHERE n = 1";
        let old = old_pairs(
            src,
            &format!("SELECT status, CAST(COUNT(*) AS TEXT) FROM ({ranked}) GROUP BY 1"),
        )?;
        let new = new_pairs(
            tx,
            "SELECT status, CAST(COUNT(*) AS TEXT) FROM studio.issued_codes GROUP BY 1",
        )?;
        compare(&mut lines, "code registry by status", &old, &new);
        let distinct = count_old(src, "SELECT COUNT(DISTINCT code) FROM dataset_issued_codes")?;
        scalar(
            &mut lines,
            "code registry: distinct codes",
            distinct,
            count_new(tx, "SELECT COUNT(*) FROM studio.issued_codes")?,
        );
    }

    if context.has("studio") {
        grouped(
            &mut lines,
            src,
            tx,
            "wristbands by status",
            ("projects_wristbands", "studio.wristbands"),
            "SELECT CAST(status AS TEXT), CAST(COUNT(*) AS TEXT) FROM {t} GROUP BY 1",
        )?;
        scalar(
            &mut lines,
            "export runs of existing wristbands",
            count_old(
                src,
                "SELECT COUNT(*) FROM export_runs e
                 WHERE EXISTS (SELECT 1 FROM projects_wristbands w WHERE w.id = e.wristband_id)",
            )?,
            count_new(tx, "SELECT COUNT(*) FROM studio.export_runs")?,
        );
        studio_lines(&mut lines, &mut skipped, src, tx, context)?;
    }

    if context.has("sales") || context.has("purchasing") || context.has("finance") {
        reports(&mut lines, src, tx, context)?;
    }

    // Every table of the copy is accounted for.
    let covered: BTreeSet<&str> = COUNTS
        .iter()
        .map(|(old, ..)| *old)
        .chain(NOT_IMPORTED.iter().map(|(name, _)| *name))
        .chain(REBUILT.iter().copied())
        .chain(project_file::tables().iter().map(|t| t.table))
        .collect();
    let mut statement = src.prepare("SELECT name FROM sqlite_master WHERE type = 'table'")?;
    let names: Vec<String> = statement
        .query_map([], |row| row.get(0))?
        .collect::<Result<_, _>>()?;
    for name in names {
        if !covered.contains(name.as_str()) {
            let quoted = name.replace('"', "\"\"");
            let rows = count_old(src, &format!("SELECT COUNT(*) FROM \"{quoted}\""))?;
            scalar(
                &mut lines,
                format!("table {name} is accounted for"),
                format!("{rows} rows, no rule"),
                "—",
            );
        } else if let Some((_, reason)) = NOT_IMPORTED.iter().find(|(table, _)| *table == name) {
            let rows = count_old(src, &format!("SELECT COUNT(*) FROM \"{name}\""))?;
            if rows > 0 {
                skipped.push(Skipped {
                    what: name,
                    rows: rows as u64,
                    reason: (*reason).into(),
                });
            }
        }
    }
    Ok((lines, skipped))
}

fn studio_lines(
    lines: &mut Vec<Line>,
    skipped: &mut Vec<Skipped>,
    src: &Connection,
    tx: &Tx<'_>,
    context: &Context<'_>,
) -> Result<(), ImportError> {
    let projects = count_old(src, "SELECT COUNT(*) FROM projects_projects")?;
    scalar(
        lines,
        "projects with a first bundle (version 1)",
        projects,
        count_new(
            tx,
            "SELECT COUNT(DISTINCT project_id) FROM studio.bundles WHERE version = 1",
        )?,
    );
    // Each bundle's file is in the store, whole.
    let mut sound = 0;
    for row in tx.query(
        "SELECT sha256, size FROM studio.bundles ORDER BY project_id",
        &[],
    )? {
        let (sha, size): (String, i64) = (row.try_get(0)?, row.try_get(1)?);
        let path = context
            .files_dir
            .join("bundles")
            .join(format!("{sha}.kemxtri"));
        if crate::bundle_store::is_sha256(&sha)
            && path.is_file()
            && studio::sha256_of(&path)? == (sha, size as u64)
        {
            sound += 1;
        }
    }
    scalar(
        lines,
        "bundle files in the file store (SHA-256 and size match)",
        count_new(tx, "SELECT COUNT(*) FROM studio.bundles")?,
        sound,
    );
    let Some(plan) = context.studio else {
        return Ok(());
    };
    let work = &plan.work;
    scalar(
        lines,
        "artwork files in the bundles",
        count_old(work, "SELECT COUNT(DISTINCT sha256) FROM artwork_artworks")?,
        plan.bundles
            .iter()
            .flat_map(|b| b.assets.iter())
            .collect::<BTreeSet<_>>()
            .len(),
    );
    // Rows of each Studio table: those of existing projects are in the
    // bundles; the rest belong to nothing and are reported.
    for table in project_file::tables() {
        let owner = match table.owner {
            kemxtri_kernel::portable::Owner::Project => "projects_projects",
            kemxtri_kernel::portable::Owner::Wristband => "projects_wristbands",
        };
        let name = table.table;
        let total = count_old(work, &format!("SELECT COUNT(*) FROM \"{name}\""))?;
        let owned = count_old(
            work,
            &format!(
                "SELECT COUNT(*) FROM \"{name}\" WHERE \"{}\" IN (SELECT id FROM {owner})",
                table.key
            ),
        )?;
        let bundled: u64 = plan
            .bundles
            .iter()
            .map(|b| b.rows.get(name).copied().unwrap_or(0))
            .sum();
        scalar(lines, format!("bundled rows {name}"), owned, bundled);
        if total > owned {
            skipped.push(Skipped {
                what: format!("{name} (studio table)"),
                rows: (total - owned) as u64,
                reason: "rows of a project or wristband that no longer exists".into(),
            });
        }
    }
    Ok(())
}

fn month_end(first: Date) -> Date {
    let (year, month) = if first.month() == Month::December {
        (first.year() + 1, Month::January)
    } else {
        (first.year(), first.month().next())
    };
    Date::from_calendar_date(year, month, 1)
        .map(|next| next.previous_day().unwrap_or(first))
        .unwrap_or(first)
}

fn field(value: &Value, path: &[&str]) -> String {
    let mut current = value;
    for key in path {
        current = &current[*key];
    }
    match current {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn months(today: Date) -> Vec<(Date, Date)> {
    let mut first = today.replace_day(1).unwrap_or(today);
    let mut months = Vec::new();
    for _ in 0..12 {
        months.push((first, month_end(first)));
        first = first
            .previous_day()
            .and_then(|day| day.replace_day(1).ok())
            .unwrap_or(first);
    }
    months.reverse();
    months
}

/// The Reports page for each of the last twelve months.
fn reports(
    lines: &mut Vec<Line>,
    src: &Connection,
    tx: &Tx<'_>,
    context: &Context<'_>,
) -> Result<(), ImportError> {
    let clock = SystemClock;
    let audit = Audit::new("verify", 0);
    let refused = |error: kemxtri_postgres::error::CommandError| {
        ImportError::Refused(format!("A report could not be built: {error}"))
    };
    for (from, to) in months(context.today) {
        let (from_text, to_text) = (from.to_string(), to.to_string());
        let month = format!("{:04}-{:02}", from.year(), u8::from(from.month()));
        let period = Period::new(&from_text, &to_text).map_err(refused)?;
        let local_ms = |date: Date, end: bool| {
            date.midnight()
                .assume_offset(UtcOffset::UTC)
                .unix_timestamp()
                * 1_000
                + if end { 86_399_999 } else { 0 }
        };

        if context.has("sales") {
            let report =
                serde_json::to_value(sales::build(tx, &clock, &audit, period).map_err(refused)?)
                    .map_err(|e| ImportError::Refused(e.to_string()))?;
            let paid = "COALESCE((SELECT SUM(p.amount_sen) FROM sales_payments p
                        WHERE p.invoice_id = i.id AND p.status = 'recorded' AND p.date <= ?2), 0)";
            let old: Vec<String> = src.query_row(
                &format!(
                    "SELECT CAST(COUNT(*) AS TEXT), CAST(COALESCE(SUM(subtotal_sen),0) AS TEXT),
                            CAST(COALESCE(SUM(tax_sen),0) AS TEXT), CAST(COALESCE(SUM(total_sen),0) AS TEXT),
                            CAST(COALESCE(SUM({paid}),0) AS TEXT)
                     FROM sales_invoices i WHERE i.status = 'issued' AND i.date >= ?1 AND i.date <= ?2"
                ),
                [&from_text, &to_text],
                |r| (0..5).map(|n| r.get(n)).collect(),
            )?;
            let new = [
                field(&report, &["totals", "count"]),
                field(&report, &["totals", "amounts", "subtotalSen"]),
                field(&report, &["totals", "amounts", "taxSen"]),
                field(&report, &["totals", "amounts", "totalSen"]),
                field(&report, &["totals", "amounts", "paidSen"]),
            ];
            scalar(
                lines,
                format!("sales report {month}: invoices, subtotal, tax, total, paid"),
                old.join(" / "),
                new.join(" / "),
            );
            let open_old: Vec<String> = src.query_row(
                &format!(
                    "SELECT CAST(COUNT(*) AS TEXT), CAST(COALESCE(SUM(total_sen - paid),0) AS TEXT) FROM (
                       SELECT i.total_sen AS total_sen, {paid} AS paid FROM sales_invoices i
                       WHERE i.status = 'issued' AND i.date <= ?2 AND ?1 IS NOT NULL) WHERE total_sen > paid"
                ),
                [&from_text, &to_text],
                |r| (0..2).map(|n| r.get(n)).collect(),
            )?;
            let open = Sales::new(tx, &clock, &audit)
                .open_invoices(&to_text)
                .map_err(|e| ImportError::Refused(e.to_string()))?;
            let open_new = format!(
                "{} / {}",
                open.len(),
                open.iter()
                    .map(|r| i128::from(r.total_sen) - i128::from(r.paid_sen))
                    .sum::<i128>()
            );
            scalar(
                lines,
                format!("sales receivables at {to_text}: invoices / outstanding"),
                open_old.join(" / "),
                open_new,
            );
        }

        if context.has("purchasing") {
            let report = serde_json::to_value(
                purchasing::build(tx, &clock, &audit, period).map_err(refused)?,
            )
            .map_err(|e| ImportError::Refused(e.to_string()))?;
            let paid = "COALESCE((SELECT SUM(p.total_sen) FROM purchasing_payments p
                        WHERE p.bill_id = b.id AND p.status = 'recorded' AND p.date <= ?2), 0)";
            let old: Vec<String> = src.query_row(
                &format!(
                    "SELECT CAST(COUNT(*) AS TEXT), CAST(COALESCE(SUM(total_sen),0) AS TEXT),
                            CAST(COALESCE(SUM({paid}),0) AS TEXT)
                     FROM purchasing_bills b WHERE b.status = 'posted' AND b.date >= ?1 AND b.date <= ?2"
                ),
                [&from_text, &to_text],
                |r| (0..3).map(|n| r.get(n)).collect(),
            )?;
            let new = [
                field(&report, &["totals", "count"]),
                field(&report, &["totals", "amounts", "totalSen"]),
                field(&report, &["totals", "amounts", "paidSen"]),
            ];
            scalar(
                lines,
                format!("purchasing report {month}: bills, total, paid"),
                old.join(" / "),
                new.join(" / "),
            );
            let open_old: Vec<String> = src.query_row(
                &format!(
                    "SELECT CAST(COUNT(*) AS TEXT), CAST(COALESCE(SUM(total_sen - paid),0) AS TEXT) FROM (
                       SELECT b.total_sen AS total_sen, {paid} AS paid FROM purchasing_bills b
                       WHERE b.status = 'posted' AND b.date <= ?2 AND ?1 IS NOT NULL) WHERE total_sen > paid"
                ),
                [&from_text, &to_text],
                |r| (0..2).map(|n| r.get(n)).collect(),
            )?;
            let open = Purchasing::new(tx, &clock, &audit)
                .open_bills(&to_text)
                .map_err(|e| ImportError::Refused(e.to_string()))?;
            let open_new = format!(
                "{} / {}",
                open.len(),
                open.iter()
                    .map(|b| i128::from(b.total_sen) - i128::from(b.paid_sen))
                    .sum::<i128>()
            );
            scalar(
                lines,
                format!("purchasing payables at {to_text}: bills / outstanding"),
                open_old.join(" / "),
                open_new,
            );
        }

        if context.has("inventory") && context.has("finance") {
            let report = serde_json::to_value(
                stock::build(tx, &clock, &audit, period, UtcOffset::UTC).map_err(refused)?,
            )
            .map_err(|e| ImportError::Refused(e.to_string()))?;
            let old: Vec<String> = src.query_row(
                "SELECT CAST(COALESCE(SUM((SELECT m.value_after_sen FROM inventory_stock_movements m
                                           WHERE m.item_id = i.id ORDER BY m.id DESC LIMIT 1)), 0) AS TEXT),
                        CAST((SELECT COUNT(*) FROM inventory_stock_movements
                              WHERE recorded_at_ms >= ?1 AND recorded_at_ms <= ?2) AS TEXT),
                        CAST((SELECT COUNT(*) FROM inventory_items) AS TEXT)
                 FROM inventory_items i",
                [local_ms(from, false), local_ms(to, true)],
                |r| (0..3).map(|n| r.get(n)).collect(),
            )?;
            let new = [
                field(&report, &["stockValueSen"]),
                report["movements"]
                    .as_array()
                    .map_or(0, Vec::len)
                    .to_string(),
                report["items"].as_array().map_or(0, Vec::len).to_string(),
            ];
            scalar(
                lines,
                format!("stock report {month}: stock value, movements in month, items"),
                old.join(" / "),
                new.join(" / "),
            );
            let books_old: i64 = src.query_row(
                "SELECT COALESCE(SUM(l.debit_sen - l.credit_sen), 0)
                 FROM finance_entry_lines l JOIN finance_entries e ON e.id = l.entry_id
                 JOIN finance_accounts a ON a.id = l.account_id
                 WHERE a.role = 'inventory' AND e.status IN ('posted', 'reversed')",
                [],
                |r| r.get(0),
            )?;
            scalar(
                lines,
                format!("stock report {month}: inventory books (sen)"),
                books_old,
                field(&report, &["inventoryBooksSen"]),
            );
        }

        if context.has("finance") {
            let report = serde_json::to_value(
                financial::profit_loss(tx, &clock, &audit, period).map_err(refused)?,
            )
            .map_err(|e| ImportError::Refused(e.to_string()))?;
            let old: Vec<String> = src.query_row(
                "SELECT CAST(COALESCE(SUM(CASE WHEN a.account_type = 'revenue' THEN l.credit_sen - l.debit_sen END), 0) AS TEXT),
                        CAST(COALESCE(SUM(CASE WHEN a.account_type = 'expense' AND a.role = 'cogs' THEN l.debit_sen - l.credit_sen END), 0) AS TEXT),
                        CAST(COALESCE(SUM(CASE WHEN a.account_type = 'expense' AND COALESCE(a.role, '') <> 'cogs' THEN l.debit_sen - l.credit_sen END), 0) AS TEXT),
                        CAST(COALESCE(SUM(CASE WHEN a.account_type = 'revenue' THEN l.credit_sen - l.debit_sen
                                               WHEN a.account_type = 'expense' THEN l.credit_sen - l.debit_sen END), 0) AS TEXT)
                 FROM finance_entry_lines l JOIN finance_entries e ON e.id = l.entry_id
                 JOIN finance_accounts a ON a.id = l.account_id
                 WHERE e.status IN ('posted', 'reversed') AND e.date >= ?1 AND e.date <= ?2",
                [&from_text, &to_text],
                |r| (0..4).map(|n| r.get(n)).collect(),
            )?;
            let new = [
                field(&report, &["revenue", "totalSen"]),
                field(&report, &["costOfGoods", "totalSen"]),
                field(&report, &["expenses", "totalSen"]),
                field(&report, &["netProfitSen"]),
            ];
            scalar(
                lines,
                format!("profit and loss {month}: revenue, cost of goods, expenses, net"),
                old.join(" / "),
                new.join(" / "),
            );

            let report = serde_json::to_value(
                financial::balance_sheet(tx, &clock, &audit, to).map_err(refused)?,
            )
            .map_err(|e| ImportError::Refused(e.to_string()))?;
            let year_start = format!("{:04}-01-01", to.year());
            let old: Vec<String> = src.query_row(
                "SELECT CAST(COALESCE(SUM(CASE WHEN a.account_type = 'asset' THEN l.debit_sen - l.credit_sen END), 0) AS TEXT),
                        CAST(COALESCE(SUM(CASE WHEN a.account_type IN ('liability', 'equity') THEN l.credit_sen - l.debit_sen END), 0)
                           + COALESCE(SUM(CASE WHEN a.account_type IN ('revenue', 'expense') THEN l.credit_sen - l.debit_sen END), 0) AS TEXT),
                        CAST(COALESCE(SUM(CASE WHEN a.account_type IN ('revenue', 'expense') AND e.date >= ?2 THEN l.credit_sen - l.debit_sen END), 0) AS TEXT)
                 FROM finance_entry_lines l JOIN finance_entries e ON e.id = l.entry_id
                 JOIN finance_accounts a ON a.id = l.account_id
                 WHERE e.status IN ('posted', 'reversed') AND e.date <= ?1",
                [&to_text, &year_start],
                |r| (0..3).map(|n| r.get(n)).collect(),
            )?;
            let new = [
                field(&report, &["totalAssetsSen"]),
                field(&report, &["totalLiabilitiesEquitySen"]),
                field(&report, &["currentYearProfitSen"]),
            ];
            scalar(
                lines,
                format!(
                    "balance sheet at {to_text}: assets, liabilities + equity, current-year profit"
                ),
                old.join(" / "),
                new.join(" / "),
            );
        }
    }
    Ok(())
}
