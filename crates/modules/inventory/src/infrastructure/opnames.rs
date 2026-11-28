//! SQLite storage for Stock Opname documents and their counted lines.

use rusqlite::{Connection, OptionalExtension, params};

use crate::domain::{Item, ItemId, OpnameId, Qty};

/// An opname as stored.
pub(crate) struct OpnameRow {
    pub(crate) id: OpnameId,
    pub(crate) number: String,
    pub(crate) posted: bool,
    pub(crate) note: String,
    pub(crate) created_at_ms: i64,
    pub(crate) posted_at_ms: Option<i64>,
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

const OPNAME_COLUMNS: &str = "id, number, status, note, created_at_ms, posted_at_ms";

fn read_opname(row: &rusqlite::Row<'_>) -> rusqlite::Result<OpnameRow> {
    let id: String = row.get(0)?;
    Ok(OpnameRow {
        id: id.parse().map_err(super::sqlite::bad(0))?,
        number: row.get(1)?,
        posted: row.get::<_, String>(2)? == "posted",
        note: row.get(3)?,
        created_at_ms: row.get(4)?,
        posted_at_ms: row.get(5)?,
    })
}

/// Every opname, newest first, with its counted lines and posted value.
pub(crate) fn all(conn: &Connection) -> rusqlite::Result<Vec<(OpnameRow, u32, i64)>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {OPNAME_COLUMNS},
            (SELECT COUNT(*) FROM inventory_opname_lines WHERE opname_id = opname.id),
            COALESCE((SELECT SUM(value_sen) FROM inventory_stock_movements
                      WHERE ref_kind = 'opname' AND ref_id = opname.id), 0)
         FROM inventory_opnames AS opname ORDER BY created_at_ms DESC, number DESC"
    ))?;
    stmt.query_map([], |row| Ok((read_opname(row)?, row.get(6)?, row.get(7)?)))?
        .collect()
}

pub(crate) fn find(conn: &Connection, id: OpnameId) -> rusqlite::Result<Option<OpnameRow>> {
    conn.query_row(
        &format!("SELECT {OPNAME_COLUMNS} FROM inventory_opnames WHERE id = ?1"),
        [id.to_string()],
        read_opname,
    )
    .optional()
}

/// The highest sequence number used in `year`'s opname numbers.
pub(crate) fn last_sequence(conn: &Connection, year: i64) -> rusqlite::Result<u32> {
    let prefix = format!("OPN-{year}-");
    let mut stmt = conn.prepare("SELECT number FROM inventory_opnames WHERE number LIKE ?1")?;
    let numbers: Vec<String> = stmt
        .query_map([format!("{prefix}%")], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(numbers
        .iter()
        .filter_map(|n| n.strip_prefix(&prefix)?.parse::<u32>().ok())
        .max()
        .unwrap_or(0))
}

pub(crate) fn insert(conn: &Connection, opname: &OpnameRow) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO inventory_opnames (id, number, status, note, created_at_ms)
         VALUES (?1, ?2, 'draft', ?3, ?4)",
        params![
            opname.id.to_string(),
            opname.number,
            opname.note,
            opname.created_at_ms
        ],
    )?;
    Ok(())
}

pub(crate) fn lines(conn: &Connection, id: OpnameId) -> rusqlite::Result<Vec<LineRow>> {
    let mut stmt = conn.prepare(
        "SELECT item_id, counted_milli, system_milli, item_code, item_name, item_category, uom
         FROM inventory_opname_lines WHERE opname_id = ?1",
    )?;
    stmt.query_map([id.to_string()], |row| {
        Ok(LineRow {
            item_id: row.get(0)?,
            counted: Qty(row.get(1)?),
            system: row.get::<_, Option<i64>>(2)?.map(Qty),
            item_code: row.get(3)?,
            item_name: row.get(4)?,
            item_category: row.get(5)?,
            uom: row.get(6)?,
        })
    })?
    .collect()
}

/// Replaces a draft's note and counted lines.
pub(crate) fn save_draft(
    conn: &Connection,
    id: OpnameId,
    note: &str,
    lines: &[(ItemId, Qty)],
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE inventory_opnames SET note = ?2 WHERE id = ?1",
        params![id.to_string(), note],
    )?;
    conn.execute(
        "DELETE FROM inventory_opname_lines WHERE opname_id = ?1",
        [id.to_string()],
    )?;
    let mut insert = conn.prepare(
        "INSERT INTO inventory_opname_lines (opname_id, item_id, counted_milli) VALUES (?1, ?2, ?3)",
    )?;
    for (item, counted) in lines {
        insert.execute(params![id.to_string(), item.to_string(), counted.0])?;
    }
    Ok(())
}

/// Records what the system held for a posted line, with the item as it was.
pub(crate) fn snapshot_line(
    conn: &Connection,
    id: OpnameId,
    item: &Item,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE inventory_opname_lines SET system_milli = ?3, item_code = ?4, item_name = ?5,
            item_category = ?6, uom = ?7
         WHERE opname_id = ?1 AND item_id = ?2",
        params![
            id.to_string(),
            item.id.to_string(),
            item.on_hand.0,
            item.code.as_str(),
            item.name.as_str(),
            item.category.as_str(),
            item.uom
        ],
    )?;
    Ok(())
}

/// Drops a line whose item no longer exists.
pub(crate) fn drop_line(conn: &Connection, id: OpnameId, item_id: &str) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM inventory_opname_lines WHERE opname_id = ?1 AND item_id = ?2",
        params![id.to_string(), item_id],
    )?;
    Ok(())
}

pub(crate) fn mark_posted(conn: &Connection, id: OpnameId, now: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE inventory_opnames SET status = 'posted', posted_at_ms = ?2 WHERE id = ?1",
        params![id.to_string(), now],
    )?;
    Ok(())
}

pub(crate) fn delete(conn: &Connection, id: OpnameId) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM inventory_opname_lines WHERE opname_id = ?1",
        [id.to_string()],
    )?;
    conn.execute(
        "DELETE FROM inventory_opnames WHERE id = ?1",
        [id.to_string()],
    )?;
    Ok(())
}
