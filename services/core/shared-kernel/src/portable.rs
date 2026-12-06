//! Which tables hold one project's rows, so a project can be copied to a
//! file and back without the copier knowing any module's columns.

/// What a table's key column identifies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    /// A project ID.
    Project,
    /// A wristband ID.
    Wristband,
}

/// How an import treats the rows already here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnImport {
    /// The rows here go, then the file's rows come in.
    Replace,
    /// The rows here stay; the file's rows overwrite those with the same
    /// primary key. For records that must never be forgotten, such as the
    /// registry of issued codes.
    Merge,
}

/// A table holding per-project rows, found by its `key` column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortableTable {
    pub table: &'static str,
    pub key: &'static str,
    pub owner: Owner,
    pub on_import: OnImport,
}

impl PortableTable {
    /// A table keyed by wristband ID in a `wristband_id` column.
    pub const fn by_wristband(table: &'static str) -> Self {
        Self {
            table,
            key: "wristband_id",
            owner: Owner::Wristband,
            on_import: OnImport::Replace,
        }
    }

    /// The same, merged on import (see [`OnImport::Merge`]).
    pub const fn merged_by_wristband(table: &'static str) -> Self {
        Self {
            on_import: OnImport::Merge,
            ..Self::by_wristband(table)
        }
    }
}
