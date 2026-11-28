//! The numbered rows of discarded drafts are kept so numbers cannot be reused.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[(1, include_str!("schema.sql"))];
