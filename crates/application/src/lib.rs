//! Application layer: one use case per file, each with a single `execute`.
//!
//! Depends only on `lar-domain`. Never on axum, sqlx or any adapter.

pub mod apps;
pub mod auth;
pub mod files;
pub mod store;
pub mod system;
pub mod terminal;
