//! Copies one SQLite table into a PostgreSQL table, column by column.

use kemxtri_postgres::{Audit, Tx};
use postgres::types::ToSql;
use rusqlite::{Connection, types::ValueRef};

use super::ImportError;

/// How a column's SQLite value maps to PostgreSQL.
#[derive(Clone, Copy)]
pub(super) enum Kind {
    Text,
    /// `INTEGER` to `BIGINT`.
    Int,
    /// `INTEGER 0/1` to `BOOLEAN`.
    Bool,
}

/// A column present in both tables, with the same name.
pub(super) struct Column {
    pub name: &'static str,
    pub kind: Kind,
}

pub(super) const fn col(name: &'static str, kind: Kind) -> Column {
    Column { name, kind }
}

type Param = Box<dyn ToSql + Sync>;

fn param(kind: Kind, value: ValueRef<'_>, column: &str) -> Result<Param, ImportError> {
    let bad = |what: &str| {
        ImportError::Refused(format!(
            "Column {column} holds {what}, not the expected type."
        ))
    };
    Ok(match (kind, value) {
        (Kind::Text, ValueRef::Null) => Box::new(None::<String>),
        (Kind::Int, ValueRef::Null) => Box::new(None::<i64>),
        (Kind::Bool, ValueRef::Null) => Box::new(None::<bool>),
        (Kind::Text, ValueRef::Text(bytes)) => {
            Box::new(String::from_utf8(bytes.to_vec()).map_err(|_| bad("text that is not UTF-8"))?)
        }
        (Kind::Int, ValueRef::Integer(n)) => Box::new(n),
        (Kind::Bool, ValueRef::Integer(n)) => Box::new(n != 0),
        _ => return Err(bad("another type")),
    })
}

/// Copies every row of `src_table` (ordered by `order_by`) into `dst_table`,
/// adding `changed_by` and `changed_at_ms` from `audit`. Returns the row count.
pub(super) fn copy_table(
    src: &Connection,
    tx: &Tx<'_>,
    src_table: &str,
    dst_table: &str,
    columns: &[Column],
    order_by: &str,
    audit: &Audit,
) -> Result<u64, ImportError> {
    let names: Vec<&str> = columns.iter().map(|column| column.name).collect();
    let select = format!(
        "SELECT {} FROM {src_table} ORDER BY {order_by}",
        names.join(", ")
    );
    let placeholders: Vec<String> = (1..=columns.len() + 2).map(|n| format!("${n}")).collect();
    let insert = format!(
        "INSERT INTO {dst_table} ({}, changed_by, changed_at_ms) VALUES ({})",
        names.join(", "),
        placeholders.join(", ")
    );
    let mut statement = src.prepare(&select)?;
    let mut rows = statement.query([])?;
    let mut count = 0;
    while let Some(row) = rows.next()? {
        let mut params: Vec<Param> = Vec::with_capacity(columns.len() + 2);
        for (index, column) in columns.iter().enumerate() {
            params.push(param(column.kind, row.get_ref(index)?, column.name)?);
        }
        params.push(Box::new(audit.user_id.clone()));
        params.push(Box::new(audit.at_ms));
        let refs: Vec<&(dyn ToSql + Sync)> = params.iter().map(|p| p.as_ref()).collect();
        tx.execute(&insert, &refs)?;
        count += 1;
    }
    Ok(count)
}
