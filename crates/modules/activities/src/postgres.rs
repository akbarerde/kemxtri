//! Storage statements for a Core transaction. Resolve and lock the actor's membership
//! and required grants before running a draft query. The first organizer parameter is
//! taken from that authorized context.

pub const MIGRATION: &str = include_str!("postgres/schema.sql");
pub const CREATE_DRAFT: &str = include_str!("postgres/create_draft.sql");
pub const GET_DRAFT: &str = include_str!("postgres/get_draft.sql");
pub const UPDATE_DRAFT: &str = include_str!("postgres/update_draft.sql");

/// A server-side lookup candidate. Apply `ActivityRecord::public_projection` before release.
pub const GET_PUBLIC_CANDIDATE: &str = include_str!("postgres/get_public_candidate.sql");
