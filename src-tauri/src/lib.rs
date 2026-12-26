//! Thin desktop shell. Business logic belongs in `tutor-core`.

mod commands;

use tauri::{Builder, Wry};

/// Builds the Tauri application.
fn build() -> Builder<Wry> {
    Builder::default()
        .manage(commands::AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::get_database_health,
            commands::get_ollama_status,
            commands::run_llm_diagnostic,
            commands::list_practice_exercises,
            commands::preview_practice_answer,
            commands::submit_practice_answer,
            commands::preview_tutor_answer,
            commands::start_or_resume_tutor,
            commands::restart_tutor_session,
            commands::submit_tutor_answer,
            commands::continue_tutor
        ])
}

/// Starts the desktop application.
///
/// Startup failures are reported on stderr; the process exits afterwards
/// instead of panicking.
pub fn run() {
    if let Err(error) = build().run(tauri::generate_context!()) {
        eprintln!("failed to run AI Math Tutor: {error}");
        std::process::exit(1);
    }
}
