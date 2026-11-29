use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};

use crate::{EntryStatus, EntrySummaryDto, JournalFilter, PostingLine};

pub(crate) enum NumberKind {
    Journal,
    Transfer,
    Expense,
}

impl NumberKind {
    pub(crate) fn next(self, conn: &Connection, year: i32) -> rusqlite::Result<String> {
        let (prefix, table) = match self {
            Self::Journal => ("JV", "finance_entries"),
            Self::Transfer => ("TRF", "finance_transfers"),
            Self::Expense => ("EXP", "finance_expenses"),
        };
        let prefix = format!("{prefix}-{year:04}-");
        let sequence: i64 = conn.query_row(
            &format!(
                "SELECT COALESCE(MAX(CAST(substr(number, ?2) AS INTEGER)), 0) + 1
                      FROM {table} WHERE number GLOB ?1"
            ),
            params![format!("{prefix}*"), prefix.len() as i64 + 1],
            |row| row.get(0),
        )?;
        Ok(format!("{prefix}{sequence:04}"))
    }
}

const COLUMNS: &str = "id, number, date, memo, source, source_id, status, reversal_of";

fn read_entry(row: &Row<'_>) -> rusqlite::Result<EntrySummaryDto> {
    Ok(EntrySummaryDto {
        id: row.get(0)?,
        number: row.get(1)?,
        date: row.get(2)?,
        memo: row.get(3)?,
        source: row.get(4)?,
        source_id: row.get(5)?,
        status: row.get(6)?,
        reversal_of: row.get(7)?,
    })
}

pub(crate) fn list(
    conn: &Connection,
    filter: &JournalFilter,
) -> rusqlite::Result<Vec<EntrySummaryDto>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNS} FROM finance_entries WHERE deleted = 0
         AND (?1 IS NULL OR date >= ?1) AND (?2 IS NULL OR date <= ?2)
         AND (?3 IS NULL OR status = ?3) AND (?4 IS NULL OR source = ?4)
         ORDER BY date DESC, id DESC"
    ))?;
    stmt.query_map(
        params![
            filter.dates.from,
            filter.dates.to,
            filter.status,
            filter.source
        ],
        read_entry,
    )?
    .collect()
}

pub(crate) fn find(conn: &Connection, id: &str) -> rusqlite::Result<Option<EntrySummaryDto>> {
    conn.query_row(
        &format!("SELECT {COLUMNS} FROM finance_entries WHERE id = ?1 AND deleted = 0"),
        [id],
        read_entry,
    )
    .optional()
}

pub(crate) fn source_entry(
    conn: &Connection,
    source: &str,
    source_id: &str,
) -> rusqlite::Result<Option<EntrySummaryDto>> {
    conn.query_row(
        &format!(
            "SELECT {COLUMNS} FROM finance_entries
                  WHERE source = ?1 AND source_id = ?2 AND reversal_of IS NULL"
        ),
        params![source, source_id],
        read_entry,
    )
    .optional()
}

pub(crate) fn sources_balance(
    conn: &Connection,
    account_id: &str,
    sources: &[&str],
    source_id_prefix: &str,
) -> rusqlite::Result<i64> {
    let placeholders = vec!["?"; sources.len()].join(", ");
    conn.query_row(
        &format!(
            "SELECT COALESCE(SUM(l.debit_sen - l.credit_sen), 0)
             FROM finance_posted_lines l JOIN finance_entries e ON e.id = l.entry_id
             WHERE l.account_id = ?1 AND substr(e.source_id, 1, length(?2)) = ?2
               AND e.source IN ({placeholders})"
        ),
        params_from_iter(
            [account_id, source_id_prefix]
                .into_iter()
                .chain(sources.iter().copied()),
        ),
        |row| row.get(0),
    )
}

pub(crate) fn insert(conn: &Connection, entry: &EntrySummaryDto) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO finance_entries (id, number, date, memo, source, source_id, status, reversal_of)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            entry.id, entry.number, entry.date, entry.memo, entry.source, entry.source_id,
            entry.status, entry.reversal_of,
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

pub(crate) fn lines(conn: &Connection, id: &str) -> rusqlite::Result<Vec<StoredLine>> {
    let mut stmt = conn.prepare(
        "SELECT account_id, debit_sen, credit_sen, memo FROM finance_entry_lines
         WHERE entry_id = ?1 ORDER BY position",
    )?;
    stmt.query_map([id], |row| {
        Ok(StoredLine {
            account_id: row.get(0)?,
            debit_sen: row.get(1)?,
            credit_sen: row.get(2)?,
            memo: row.get(3)?,
        })
    })?
    .collect()
}

pub(crate) fn add_lines(
    conn: &Connection,
    id: &str,
    lines: &[PostingLine],
) -> rusqlite::Result<()> {
    let mut stmt = conn.prepare(
        "INSERT INTO finance_entry_lines (entry_id, position, account_id, debit_sen, credit_sen, memo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
    )?;
    for (position, line) in (0i64..).zip(lines) {
        stmt.execute(params![
            id,
            position,
            line.account_id,
            line.debit_sen,
            line.credit_sen,
            line.memo
        ])?;
    }
    Ok(())
}

pub(crate) fn save_draft(
    conn: &Connection,
    id: &str,
    date: &str,
    memo: &str,
    lines: &[PostingLine],
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE finance_entries SET date = ?2, memo = ?3 WHERE id = ?1",
        params![id, date, memo],
    )?;
    conn.execute("DELETE FROM finance_entry_lines WHERE entry_id = ?1", [id])?;
    add_lines(conn, id, lines)
}

pub(crate) fn delete_draft(conn: &Connection, id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE finance_entries SET deleted = 1, memo = '' WHERE id = ?1",
        [id],
    )?;
    conn.execute("DELETE FROM finance_entry_lines WHERE entry_id = ?1", [id])?;
    Ok(())
}

pub(crate) fn set_status(conn: &Connection, id: &str, status: EntryStatus) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE finance_entries SET status = ?2 WHERE id = ?1",
        params![id, status],
    )?;
    Ok(())
}
