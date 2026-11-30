//! PostgreSQL storage for Stock Opname documents and their counted lines.

use ::postgres::Row;
use kemxtri_postgres::{Audit, Tx};

use super::postgres::{Saved, StoreError};
use crate::domain::{Item, ItemId, OpnameId, Qty};

type Stored<T> = Result<T, StoreError>;

/// An opname as stored.
pub(crate) struct OpnameRow {
    pub(crate) id: OpnameId,
    pub(crate) number: String,
    pub(crate) posted: bool,
    pub(crate) note: String,
    pub(crate) created_at_ms: i64,
    pub(crate) posted_at_ms: Option<i64>,
    pub(crate) version: i64,
}

/// A counted line as stored; the item snapshot is filled when posted.
pub(crate) struct LineRow {
    pub(crate) item_id: String,
    pub(crate) counted: Qty,
    pub(crate) system: Option<Qty>,
    pub(crate) item_code: Option<String>,
    pub(crate) item_name: Option<String>,
    pub(crate) item_category: Option<String>,
    pub(crate) uom: Option<String>,
}

const OPNAME_COLUMNS: &str = "id, number, status, note, created_at_ms, posted_at_ms, version";

fn read_opname(row: &Row) -> Stored<OpnameRow> {
    Ok(OpnameRow {
        id: row
            .try_get::<_, String>(0)?
            .parse()
            .map_err(|_| StoreError::Corrupt("an opname id"))?,
        number: row.try_get(1)?,
        posted: row.try_get::<_, String>(2)? == "posted",
        note: row.try_get(3)?,
        created_at_ms: row.try_get(4)?,
        posted_at_ms: row.try_get(5)?,
        version: row.try_get(6)?,
    })
}

/// Every opname, newest first, with its counted lines and posted value.
pub(crate) fn all(tx: &Tx<'_>) -> Stored<Vec<(OpnameRow, u32, i64)>> {
    tx.query(
        &format!(
            "SELECT {OPNAME_COLUMNS},
                (SELECT COUNT(*) FROM inventory.opname_lines WHERE opname_id = opname.id),
                COALESCE((SELECT SUM(value_sen) FROM inventory.stock_movements
                          WHERE ref_kind = 'opname' AND ref_id = opname.id), 0)::BIGINT
             FROM inventory.opnames AS opname
             ORDER BY created_at_ms DESC, number COLLATE \"C\" DESC"
        ),
        &[],
    )?
    .iter()
    .map(|row| {
        Ok((
            read_opname(row)?,
            row.try_get::<_, i64>(7)? as u32,
            row.try_get(8)?,
        ))
    })
    .collect()
}

pub(crate) fn find(tx: &Tx<'_>, id: OpnameId) -> Stored<Option<OpnameRow>> {
    tx.query_opt(
        &format!("SELECT {OPNAME_COLUMNS} FROM inventory.opnames WHERE id = $1"),
        &[&id.to_string()],
    )?
    .as_ref()
    .map(read_opname)
    .transpose()
}

/// The opname's row, locked for a change.
pub(crate) fn find_locked(tx: &Tx<'_>, id: OpnameId) -> Stored<Option<OpnameRow>> {
    tx.query_opt(
        &format!("SELECT {OPNAME_COLUMNS} FROM inventory.opnames WHERE id = $1 FOR UPDATE"),
        &[&id.to_string()],
    )?
    .as_ref()
    .map(read_opname)
    .transpose()
}

/// The highest sequence number used in `year`'s opname numbers. Takes a
/// transaction-scoped lock first, so two new drafts never get one number.
pub(crate) fn last_sequence(tx: &Tx<'_>, year: i64) -> Stored<u32> {
    let prefix = format!("OPN-{year}-");
    tx.query_one(
        "SELECT pg_advisory_xact_lock(hashtext('inventory.opname'))",
        &[],
    )?;
    let numbers: Vec<String> = tx
        .query(
            "SELECT number FROM inventory.opnames WHERE starts_with(number, $1)",
            &[&prefix],
        )?
        .iter()
        .map(|row| row.try_get(0))
        .collect::<Result<_, _>>()?;
    Ok(numbers
        .iter()
        .filter_map(|n| n.strip_prefix(&prefix)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0))
}

pub(crate) fn insert(tx: &Tx<'_>, audit: &Audit, opname: &OpnameRow) -> Stored<()> {
    tx.execute(
        "INSERT INTO inventory.opnames
            (id, number, status, note, created_at_ms, changed_by, changed_at_ms)
         VALUES ($1, $2, 'draft', $3, $4, $5, $6)",
        &[
            &opname.id.to_string(),
            &opname.number,
            &opname.note,
            &opname.created_at_ms,
            &audit.user_id,
            &audit.at_ms,
        ],
    )?;
    Ok(())
}

pub(crate) fn lines(tx: &Tx<'_>, id: OpnameId) -> Stored<Vec<LineRow>> {
    tx.query(
        "SELECT item_id, counted_milli, system_milli, item_code, item_name, item_category, uom
         FROM inventory.opname_lines WHERE opname_id = $1 ORDER BY item_id COLLATE \"C\"",
        &[&id.to_string()],
    )?
    .iter()
    .map(|row| {
        Ok(LineRow {
            item_id: row.try_get(0)?,
            counted: Qty(row.try_get(1)?),
            system: row.try_get::<_, Option<i64>>(2)?.map(Qty),
            item_code: row.try_get(3)?,
            item_name: row.try_get(4)?,
            item_category: row.try_get(5)?,
            uom: row.try_get(6)?,
        })
    })
    .collect()
}

/// Replaces a draft's note and counted lines. `expected` is the version the
/// editor loaded (`None` skips the check).
pub(crate) fn save_draft(
    tx: &Tx<'_>,
    audit: &Audit,
    id: OpnameId,
    note: &str,
    lines: &[(ItemId, Qty)],
    expected: Option<i64>,
) -> Stored<Saved> {
    let saved = tx.execute(
        "UPDATE inventory.opnames SET note = $2, version = version + 1,
            changed_by = $3, changed_at_ms = $4
         WHERE id = $1 AND ($5::BIGINT IS NULL OR version = $5)",
        &[
            &id.to_string(),
            &note,
            &audit.user_id,
            &audit.at_ms,
            &expected,
        ],
    )?;
    if saved == 0 {
        return Ok(Saved::Stale);
    }
    tx.execute(
        "DELETE FROM inventory.opname_lines WHERE opname_id = $1",
        &[&id.to_string()],
    )?;
    for (item, counted) in lines {
        tx.execute(
            "INSERT INTO inventory.opname_lines
                (opname_id, item_id, counted_milli, changed_by, changed_at_ms)
             VALUES ($1, $2, $3, $4, $5)",
            &[
                &id.to_string(),
                &item.to_string(),
                &counted.0,
                &audit.user_id,
                &audit.at_ms,
            ],
        )?;
    }
    Ok(Saved::Done)
}

/// Records what the system held for a posted line, with the item as it was.
pub(crate) fn snapshot_line(tx: &Tx<'_>, audit: &Audit, id: OpnameId, item: &Item) -> Stored<()> {
    tx.execute(
        "UPDATE inventory.opname_lines SET system_milli = $3, item_code = $4, item_name = $5,
            item_category = $6, uom = $7, changed_by = $8, changed_at_ms = $9
         WHERE opname_id = $1 AND item_id = $2",
        &[
            &id.to_string(),
            &item.id.to_string(),
            &item.on_hand.0,
            &item.code.as_str(),
            &item.name.as_str(),
            &item.category.as_str(),
            &item.uom,
            &audit.user_id,
            &audit.at_ms,
        ],
    )?;
    Ok(())
}

/// Drops a line whose item no longer exists.
pub(crate) fn drop_line(tx: &Tx<'_>, id: OpnameId, item_id: &str) -> Stored<()> {
    tx.execute(
        "DELETE FROM inventory.opname_lines WHERE opname_id = $1 AND item_id = $2",
        &[&id.to_string(), &item_id],
    )?;
    Ok(())
}

pub(crate) fn mark_posted(tx: &Tx<'_>, audit: &Audit, id: OpnameId, now: i64) -> Stored<()> {
    tx.execute(
        "UPDATE inventory.opnames SET status = 'posted', posted_at_ms = $2,
            version = version + 1, changed_by = $3, changed_at_ms = $4 WHERE id = $1",
        &[&id.to_string(), &now, &audit.user_id, &audit.at_ms],
    )?;
    Ok(())
}

pub(crate) fn delete(tx: &Tx<'_>, id: OpnameId) -> Stored<()> {
    tx.execute(
        "DELETE FROM inventory.opname_lines WHERE opname_id = $1",
        &[&id.to_string()],
    )?;
    tx.execute(
        "DELETE FROM inventory.opnames WHERE id = $1",
        &[&id.to_string()],
    )?;
    Ok(())
}
