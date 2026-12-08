//! Local application configuration.
//!
//! The database path rule is shared by every entry point so the desktop app,
//! the future command-line tool and tests all resolve the same file.

use std::path::{Path, PathBuf};

use crate::error::ConfigError;

/// Directory created below the OS local application data directory.
pub const APP_DIR_NAME: &str = "ai-math-tutor";

/// Database file name used inside [`APP_DIR_NAME`].
pub const DB_FILE_NAME: &str = "tutor.sqlite3";

/// Environment variable that overrides the database location.
pub const DB_PATH_ENV: &str = "TUTOR_DB_PATH";

/// Resolves the database file path from an optional explicit override.
///
/// An explicit empty or whitespace-only value is an error, not a fallback.
/// Relative overrides resolve against the current working directory.
pub fn resolve_database_path(override_path: Option<PathBuf>) -> Result<PathBuf, ConfigError> {
    match override_path {
        Some(path) => {
            if path.as_os_str().to_string_lossy().trim().is_empty() {
                return Err(ConfigError::EmptyOverride);
            }
            if path.is_absolute() || has_windows_root(&path) {
                return Ok(path);
            }
            let current =
                std::env::current_dir().map_err(|_| ConfigError::MissingWorkingDirectory)?;
            Ok(current.join(path))
        }
        None => default_database_path(),
    }
}

/// Resolves the database path from `TUTOR_DB_PATH`, falling back to the OS
/// local application data directory.
pub fn resolve_database_path_from_env() -> Result<PathBuf, ConfigError> {
    let override_path = std::env::var_os(DB_PATH_ENV).map(PathBuf::from);
    resolve_database_path(override_path)
}

/// Default database path: `<local app data>/ai-math-tutor/tutor.sqlite3`.
fn default_database_path() -> Result<PathBuf, ConfigError> {
    let base = dirs::data_local_dir().ok_or(ConfigError::MissingLocalDataDirectory)?;
    Ok(default_database_path_in(&base))
}

/// Pure composition of the default path below a caller-provided base directory.
fn default_database_path_in(base: &Path) -> PathBuf {
    base.join(APP_DIR_NAME).join(DB_FILE_NAME)
}

/// Windows treats `C:\...`, `\\server\share` and rooted `\...` paths as
/// absolute even when built manually; `Path::is_absolute` already covers these,
/// so this helper only exists to keep the intent explicit on every platform.
fn has_windows_root(path: &Path) -> bool {
    path.components().next().is_some_and(|component| {
        matches!(
            component,
            std::path::Component::Prefix(_) | std::path::Component::RootDir
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_override_is_returned_unchanged() {
        let path = std::env::temp_dir().join("ai-tutor-config-test.sqlite3");
        let resolved = resolve_database_path(Some(path.clone())).expect("absolute override");
        assert_eq!(resolved, path);
    }

    #[test]
    fn relative_override_resolves_against_the_working_directory() {
        let relative = PathBuf::from("data").join("tutor.sqlite3");
        let resolved = resolve_database_path(Some(relative.clone())).expect("relative override");
        let expected = std::env::current_dir()
            .expect("working directory")
            .join(relative);
        assert_eq!(resolved, expected);
    }

    #[test]
    fn empty_override_is_an_error() {
        let error = resolve_database_path(Some(PathBuf::new())).expect_err("empty override");
        assert_eq!(error, ConfigError::EmptyOverride);
        assert_eq!(error.code(), "INVALID_CONFIG");
    }

    #[test]
    fn whitespace_override_is_an_error() {
        let error = resolve_database_path(Some(PathBuf::from("   "))).expect_err("whitespace");
        assert_eq!(error, ConfigError::EmptyOverride);
    }

    #[test]
    fn default_path_uses_the_application_directory() {
        let base = PathBuf::from("base");
        let path = default_database_path_in(&base);
        assert!(path.ends_with(Path::new(APP_DIR_NAME).join(DB_FILE_NAME)));
    }

    #[test]
    fn default_path_is_available_on_this_host() {
        let path = resolve_database_path(None).expect("default path");
        assert!(path.is_absolute());
        assert!(path.ends_with(Path::new(APP_DIR_NAME).join(DB_FILE_NAME)));
    }
}
