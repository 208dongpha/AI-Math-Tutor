//! Thin desktop shell. Business logic belongs in `tutor-core`.

use tauri::{Builder, Wry};

/// Builds the Tauri application.
fn build() -> Builder<Wry> {
    Builder::default()
}

/// Starts the desktop application.
///
/// Startup failures are reported on stderr; the process exits afterwards
/// instead of panicking.
pub fn run() {
    if let Err(error) = build().run(tauri::generate_context!()) {
        eprintln!("failed to run AI Math Tutor: {error}");
    }
}
