//! Application layer: one use case per file, each with a single `execute`.
//!
//! Depends only on `lar-domain`. Never on axum, sqlx or any adapter.

pub mod auth;
pub mod files;
pub mod migration;
pub mod system;
pub mod terminal;
