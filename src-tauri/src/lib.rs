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

#[cfg(test)]
mod icon_tests {
    const ICON: &[u8] = include_bytes!("../icons/icon.ico");

    #[test]
    fn bundled_windows_icon_contains_all_taskbar_sizes() {
        assert_eq!(&ICON[..4], &[0, 0, 1, 0], "valid ICO header");
        let count = u16::from_le_bytes([ICON[4], ICON[5]]) as usize;
        assert_eq!(count, 7);
        let mut entries = Vec::new();
        for index in 0..count {
            let offset = 6 + index * 16;
            let width = if ICON[offset] == 0 {
                256
            } else {
                u32::from(ICON[offset])
            };
            let height = if ICON[offset + 1] == 0 {
                256
            } else {
                u32::from(ICON[offset + 1])
            };
            let bpp = u16::from_le_bytes([ICON[offset + 6], ICON[offset + 7]]);
            entries.push((width, height, bpp));
        }
        assert_eq!(
            entries,
            vec![
                (16, 16, 32),
                (24, 24, 32),
                (32, 32, 32),
                (48, 48, 32),
                (64, 64, 32),
                (128, 128, 32),
                (256, 256, 32),
            ]
        );
    }

    #[test]
    fn tauri_config_uses_repo_relative_icon_without_machine_paths() {
        let config: serde_json::Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).expect("tauri config JSON");
        assert_eq!(
            config["bundle"]["icon"],
            serde_json::json!(["icons/icon.ico"])
        );
        let raw = include_str!("../tauri.conf.json");
        assert!(!raw.contains("D:\\"));
        assert!(!raw.contains("DevTools"));
        assert!(!raw.contains("brand-mark.ico"));
    }
}
