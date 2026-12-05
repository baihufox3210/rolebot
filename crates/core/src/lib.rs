//! Shared building blocks for the bot and the web dashboard.
//!
//! Layering:
//! - [`config`]   – runtime configuration loaded from the environment
//! - [`db`]       – connection pool + embedded migrations
//! - [`models`]   – plain domain types
//! - [`repo`]     – persistence (one repository per feature)
//! - [`services`] – use-cases that combine Discord calls and persistence
//!
//! Both front-ends (gateway bot and HTTP dashboard) only talk to services and
//! repositories, so adding a new feature means adding a model, a repo and a
//! service here, then wiring it into whichever front-end needs it.

pub mod config;
pub mod db;
pub mod emoji;
pub mod error;
pub mod fixed_marriages;
pub mod models;
pub mod repo;
pub mod services;

pub use config::Config;
pub use error::{CoreError, CoreResult};
