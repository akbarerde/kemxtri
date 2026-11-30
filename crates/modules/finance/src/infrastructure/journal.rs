use ::postgres::Row;
use kemxtri_postgres::{Audit, Tx};

use super::Stored;
use crate::{EntryStatus, EntrySummaryDto, JournalFilter, PostingLine};

pub(crate) enum NumberKind {
    Journal,
    Transfer,
    Expense,
}

impl NumberKind {
    /// The next number of the series in `year`. A transaction-scoped lock is
    /// taken first, so two documents of one series never share a number.
    pub(crate) fn next(self, tx: &Tx<'_>, year: i32) -> Stored<String> {
        let (prefix, table) = match self {
            Self::Journal => ("JV", "finance.entries"),
            Self::Transfer => ("TRF", "finance.transfers"),
            Self::Expense => ("EXP", "finance.expenses"),
        };
        let prefix = format!("{prefix}-{year:04}-");
        tx.query_one(
            "SELECT pg_advisory_xact_lock(hashtext($1))",
            &[&format!("{table}.{year}")],
        )?;
        let sequence: i64 = tx
            .query_one(
                &format!(
                    "SELECT COALESCE(MAX(CAST(substr(number, $2) AS BIGINT)), 0) + 1
                     FROM {table} WHERE starts_with(number, $1)"
                ),
                &[&prefix, &(prefix.len() as i32 + 1)],
            )?
            .try_get(0)?;
        Ok(format!("{prefix}{sequence:04}"))
    }
}

const COLUMNS: &str = "id, number, date, memo, source, source_id, status, reversal_of, version";

fn read_entry(row: &Row) -> Stored<EntrySummaryDto> {
    Ok(EntrySummaryDto {
        id: row.try_get(0)?,
        number: row.try_get(1)?,
        date: row.try_get(2)?,
        memo: row.try_get(3)?,
        source: row.try_get(4)?,
        source_id: row.try_get(5)?,
        status: row.try_get(6)?,
        reversal_of: row.try_get(7)?,
        version: row.try_get::<_, i64>(8)? as f64,
    })
}

pub(crate) fn list(tx: &Tx<'_>, filter: &JournalFilter) -> Stored<Vec<EntrySummaryDto>> {
    tx.query(
        &format!(
            "SELECT {COLUMNS} FROM finance.entries WHERE NOT deleted
             AND ($1::TEXT IS NULL OR date >= $1) AND ($2::TEXT IS NULL OR date <= $2)
             AND ($3::TEXT IS NULL OR status = $3) AND ($4::TEXT IS NULL OR source = $4)
             ORDER BY date COLLATE \"C\" DESC, id COLLATE \"C\" DESC"
        ),
        &[
            &filter.dates.from,
            &filter.dates.to,
            &filter.status,
            &filter.source,
        ],
    )?
    .iter()
    .map(read_entry)
    .collect()
}

pub(crate) fn find(tx: &Tx<'_>, id: &str) -> Stored<Option<EntrySummaryDto>> {
    tx.query_opt(
        &format!("SELECT {COLUMNS} FROM finance.entries WHERE id = $1 AND NOT deleted"),
        &[&id],
    )?
    .as_ref()
    .map(read_entry)
    .transpose()
}

/// Locks the entry's row until the transaction ends.
pub(crate) fn lock(tx: &Tx<'_>, id: &str) -> Stored<()> {
    tx.query_opt(
        "SELECT 1 FROM finance.entries WHERE id = $1 FOR UPDATE",
        &[&id],
    )?;
    Ok(())
}

pub(crate) fn source_entry(
    tx: &Tx<'_>,
    source: &str,
    source_id: &str,
) -> Stored<Option<EntrySummaryDto>> {
    tx.query_opt(
        &format!(
            "SELECT {COLUMNS} FROM finance.entries
             WHERE source = $1 AND source_id = $2 AND reversal_of IS NULL"
        ),
        &[&source, &source_id],
    )?
    .as_ref()
    .map(read_entry)
    .transpose()
}

pub(crate) fn sources_balance(
    tx: &Tx<'_>,
    account_id: &str,
    sources: &[&str],
    source_id_prefix: &str,
) -> Stored<i64> {
    let sources: Vec<String> = sources.iter().map(|source| (*source).to_owned()).collect();
    Ok(tx
        .query_one(
            "SELECT COALESCE(SUM(l.debit_sen - l.credit_sen), 0)::BIGINT
             FROM finance.posted_lines l JOIN finance.entries e ON e.id = l.entry_id
             WHERE l.account_id = $1 AND starts_with(e.source_id, $2)
               AND e.source = ANY($3::TEXT[])",
            &[&account_id, &source_id_prefix, &sources],
        )?
        .try_get(0)?)
}

pub(crate) fn insert(tx: &Tx<'_>, audit: &Audit, entry: &EntrySummaryDto) -> Stored<()> {
    tx.execute(
        "INSERT INTO finance.entries (id, number, date, memo, source, source_id, status,
             reversal_of, changed_by, changed_at_ms)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        &[
            &entry.id,
            &entry.number,
            &entry.date,
            &entry.memo,
            &entry.source,
            &entry.source_id,
            &entry.status,
            &entry.reversal_of,
            &audit.user_id,
            &audit.at_ms,
        ],
    )?;
    Ok(())
}

/// Deleted accounts can leave an unset account on a draft line.
pub(crate) struct StoredLine {
    pub(crate) account_id: Option<String>,
    pub(crate) debit_sen: i64,
    pub(crate) credit_sen: i64,
    pub(crate) memo: String,
}

pub(crate) fn lines(tx: &Tx<'_>, id: &str) -> Stored<Vec<StoredLine>> {
    tx.query(
        "SELECT account_id, debit_sen, credit_sen, memo FROM finance.entry_lines
         WHERE entry_id = $1 ORDER BY position",
        &[&id],
    )?
    .iter()
    .map(|row| {
        Ok(StoredLine {
            account_id: row.try_get(0)?,
            debit_sen: row.try_get(1)?,
            credit_sen: row.try_get(2)?,
            memo: row.try_get(3)?,
        })
    })
    .collect()
}

pub(crate) fn add_lines(tx: &Tx<'_>, audit: &Audit, id: &str, lines: &[PostingLine]) -> Stored<()> {
    for (position, line) in (0i64..).zip(lines) {
        tx.execute(
            "INSERT INTO finance.entry_lines (entry_id, position, account_id, debit_sen,
                 credit_sen, memo, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            &[
                &id,
                &position,
                &line.account_id,
                &line.debit_sen,
                &line.credit_sen,
                &line.memo,
                &audit.user_id,
                &audit.at_ms,
            ],
        )?;
    }
    Ok(())
}

/// Saves a draft; `false` when its version is no longer `expected`.
pub(crate) fn save_draft(
    tx: &Tx<'_>,
    audit: &Audit,
    id: &str,
    date: &str,
    memo: &str,
    lines: &[PostingLine],
    expected: Option<i64>,
) -> Stored<bool> {
    let rows = tx.execute(
        "UPDATE finance.entries SET date = $2, memo = $3, version = version + 1,
             changed_by = $4, changed_at_ms = $5
         WHERE id = $1 AND ($6::BIGINT IS NULL OR version = $6)",
        &[&id, &date, &memo, &audit.user_id, &audit.at_ms, &expected],
    )?;
    if rows == 0 {
        return Ok(false);
    }
    tx.execute(
        "DELETE FROM finance.entry_lines WHERE entry_id = $1",
        &[&id],
    )?;
    add_lines(tx, audit, id, lines)?;
    Ok(true)
}

pub(crate) fn delete_draft(tx: &Tx<'_>, audit: &Audit, id: &str) -> Stored<()> {
    tx.execute(
        "UPDATE finance.entries SET deleted = TRUE, memo = '', version = version + 1,
             changed_by = $2, changed_at_ms = $3 WHERE id = $1",
        &[&id, &audit.user_id, &audit.at_ms],
    )?;
    tx.execute(
        "DELETE FROM finance.entry_lines WHERE entry_id = $1",
        &[&id],
    )?;
    Ok(())
}

pub(crate) fn set_status(tx: &Tx<'_>, audit: &Audit, id: &str, status: EntryStatus) -> Stored<()> {
    tx.execute(
        "UPDATE finance.entries SET status = $2, version = version + 1,
             changed_by = $3, changed_at_ms = $4 WHERE id = $1",
        &[&id, &status, &audit.user_id, &audit.at_ms],
    )?;
    Ok(())
}
