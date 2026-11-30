#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
//! Pure domain logic for Pumpkin Unified Core.
//!
//! Nothing in this crate talks to the Pumpkin host. Everything here can be
//! compiled and tested on a normal desktop target, which keeps the rules that
//! matter (permissions, money, parsing, persistence formats) verifiable even
//! when the WebAssembly host is not available.

/// Small argument and number parsing helpers.
pub mod args;
/// Configuration schema, defaults, validation and TOML conversion.
pub mod config;
/// Money storage, parsing and formatting.
pub mod economy;
/// Persisted data models.
pub mod model;
/// Group and user permission resolution.
pub mod permissions;
/// Atomic JSON file storage.
pub mod store;
/// Legacy Minecraft colour code parsing into a host-neutral representation.
pub mod text;
/// Duration parsing, formatting and calendar helpers.
pub mod time;

/// The crate version, taken from `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
