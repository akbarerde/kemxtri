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
    /// JSON in `TEXT` to `JSONB`.
    Json,
}

/// A column present in both tables, with the same name.
pub(super) struct Column {
    pub name: &'static str,
    pub kind: Kind,
}

pub(super) const fn col(name: &'static str, kind: Kind) -> Column {
    Column { name, kind }
}

/// One table to copy.
pub(super) struct Table<'a> {
    pub src: &'a str,
    pub dst: &'a str,
    pub columns: &'a [Column],
    pub order_by: &'a str,
    /// The destination's `id` is `GENERATED ALWAYS AS IDENTITY`: keep the
    /// source's ids, then continue the sequence after the highest.
    pub identity: bool,
    /// An `ON CONFLICT …` clause for rows the migration already created.
    pub on_conflict: &'a str,
}

impl<'a> Table<'a> {
    pub(super) fn new(
        src: &'a str,
        dst: &'a str,
        columns: &'a [Column],
        order_by: &'a str,
    ) -> Self {
        Self {
            src,
            dst,
            columns,
            order_by,
            identity: false,
            on_conflict: "",
        }
    }

    /// Keeps the source's ids in an identity column.
    pub(super) fn with_identity(mut self) -> Self {
        self.identity = true;
        self
    }

    pub(super) fn with_conflict(mut self, clause: &'a str) -> Self {
        self.on_conflict = clause;
        self
    }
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
        (Kind::Json, ValueRef::Null) => Box::new(None::<serde_json::Value>),
        (Kind::Json, ValueRef::Text(bytes)) => Box::new(
            serde_json::from_slice::<serde_json::Value>(bytes).map_err(|_| bad("invalid JSON"))?,
        ),
        (Kind::Text, ValueRef::Text(bytes)) => {
            Box::new(String::from_utf8(bytes.to_vec()).map_err(|_| bad("text that is not UTF-8"))?)
        }
        (Kind::Int, ValueRef::Integer(n)) => Box::new(n),
        (Kind::Bool, ValueRef::Integer(n)) => Box::new(n != 0),
        _ => return Err(bad("another type")),
    })
}

/// Copies every row of `table.src` into `table.dst`, adding `changed_by` and
/// `changed_at_ms` from `audit`. Returns the row count.
pub(super) fn copy_table(
    src: &Connection,
    tx: &Tx<'_>,
    audit: &Audit,
    table: &Table<'_>,
) -> Result<u64, ImportError> {
    let names: Vec<&str> = table.columns.iter().map(|column| column.name).collect();
    let select = format!(
        "SELECT {} FROM {} ORDER BY {}",
        names.join(", "),
        table.src,
        table.order_by
    );
    let placeholders: Vec<String> = (1..=table.columns.len() + 2)
        .map(|n| format!("${n}"))
        .collect();
    let overriding = if table.identity {
        " OVERRIDING SYSTEM VALUE"
    } else {
        ""
    };
    let insert = format!(
        "INSERT INTO {} ({}, changed_by, changed_at_ms){overriding} VALUES ({}) {}",
        table.dst,
        names.join(", "),
        placeholders.join(", "),
        table.on_conflict,
    );
    let mut statement = src.prepare(&select)?;
    let mut rows = statement.query([])?;
    let mut count = 0;
    while let Some(row) = rows.next()? {
        let mut params: Vec<Param> = Vec::with_capacity(table.columns.len() + 2);
        for (index, column) in table.columns.iter().enumerate() {
            params.push(param(column.kind, row.get_ref(index)?, column.name)?);
        }
        params.push(Box::new(audit.user_id.clone()));
        params.push(Box::new(audit.at_ms));
        let refs: Vec<&(dyn ToSql + Sync)> = params.iter().map(|p| p.as_ref()).collect();
        tx.execute(&insert, &refs)?;
        count += 1;
    }
    if table.identity {
        tx.query_one(
            &format!(
                "SELECT setval(pg_get_serial_sequence('{dst}', 'id'),
                    COALESCE(MAX(id), 1), MAX(id) IS NOT NULL) FROM {dst}",
                dst = table.dst
            ),
            &[],
        )?;
    }
    Ok(count)
}
