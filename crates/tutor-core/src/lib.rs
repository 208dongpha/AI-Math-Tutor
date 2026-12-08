//! Core logic shared by the desktop shell and future command-line entry points.
//!
//! This crate must never depend on Tauri: the desktop layer stays thin and the
//! same rules are reused by every entry point.

pub mod config;
pub mod db;
pub mod error;

pub use config::{
    APP_DIR_NAME, DB_FILE_NAME, DB_PATH_ENV, resolve_database_path, resolve_database_path_from_env,
};
pub use db::{Database, DatabaseHealth, DatabaseOptions, SCHEMA_VERSION};
pub use error::{ConfigError, DbError};

/// Version reported by the crate manifest.
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::CRATE_VERSION;

    #[test]
    fn crate_version_matches_manifest() {
        assert_eq!(CRATE_VERSION, "0.1.0");
    }
}
