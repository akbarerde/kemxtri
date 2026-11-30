//! Schema steps for the `finance` schema. The numbers of discarded drafts
//! are kept (as rows marked deleted) so numbers cannot be reused.

pub(crate) const MIGRATIONS: &[(u32, &str)] = &[(1, include_str!("schema.sql"))];
