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

/// A table holding per-project rows, found by its `key` column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortableTable {
    pub table: &'static str,
    pub key: &'static str,
    pub owner: Owner,
}

impl PortableTable {
    /// A table keyed by wristband ID in a `wristband_id` column.
    pub const fn by_wristband(table: &'static str) -> Self {
        Self {
            table,
            key: "wristband_id",
            owner: Owner::Wristband,
        }
    }
}
