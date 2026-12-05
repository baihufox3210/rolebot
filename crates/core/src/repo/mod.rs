//! Persistence. One repository per feature keeps queries close to the
//! feature they serve and lets features evolve their schema independently.

mod marriage;
mod reaction_roles;

pub use marriage::MarriageRepo;
pub use reaction_roles::{PanelRecord, ReactionRoleRepo};

/// SQLite stores INTEGER as i64; Discord snowflakes fit in the positive range.
pub(crate) fn to_db(id: u64) -> i64 {
    id as i64
}

pub(crate) fn from_db(id: i64) -> u64 {
    id as u64
}
