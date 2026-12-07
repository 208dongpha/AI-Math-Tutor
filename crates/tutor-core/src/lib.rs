//! Core logic shared by the desktop shell and future command-line entry points.
//!
//! This crate must never depend on Tauri: the desktop layer stays thin and the
//! same rules are reused by every entry point.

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
