# Active M1 handoff: English interface, themes and typography

Owner instructions through 2026-12-08. Codex remains Architect/Reviewer. DeepSeek remains the only Developer and QA executor; no additional AI agent is assigned. Coordinate through Herdr and keep evidence in repository files. Work directly on `main` under the recorded Owner exception. Only one agent writes the repository at a time.

## Current requested work

1. Make the entire current project English: interface, errors, tests, README, specification and documentation. No i18n framework or changes to stable error codes/protocol identifiers. Translate historical prose with explicit provenance; do not change technical acceptance criteria. Preserve UTF-8 regression coverage with English fixture text containing multibyte characters.
2. Status/label text must have **no border, pill, decorative frame or background**. Keep semantic text color and readable labels. Functional control affordances, keyboard focus and structural separators remain accessible.
3. Implement user-selectable **Dark and Light** themes with a clear English Theme control. Persist explicit choice locally. With no stored choice, use the OS preference. Apply theme before first paint. Follow the current [UI contract](ui-design.md), including contrast and responsive panels.
4. Typography should feel like **Claude chat**, superseding the earlier Claude Code/all-monospace request: Inter for navigation/controls, Source Serif 4 for response/reading text, Cascadia/system monospace only for formulas/code/metrics. Keep AI Math Tutor's own identity; the Owner later changed the palette from navy to fully monochrome black-white, so use the current [UI contract](ui-design.md) tokens. Bundle fonts and licenses locally; do not load fonts from a runtime CDN.
5. Verify both themes in the native desktop app, theme selection/persistence, English labels, focus/contrast and absence of text-label frames. Capture fresh English screenshots and distinguish historical captures. Run focused tests and all six required gates before pushes. Do not claim M1 is complete or approve implementation without independent review and Owner sign-off.

## Completed commits

- `af163be`: SQLite storage.
- `1aaf672`: original navy diagnostic shell, with scoped review/evidence in later commits.
- `258819f`: testable local Ollama adapter.
- `e4e7e6f`: Vite watcher EBUSY fix. Ignore `**/target/**` and `**/src-tauri/**`; regression failed before and passed after while frontend changes remained observable. Real `npm run tauri -- dev` stayed HTTP 200 through a concurrent Rust rebuild; log `D:\DevTools\Logs\m1-tauri-dev-fixed.log` recorded zero EBUSY occurrences.
- `75761fe`: text-only status style.
- `6f22b71`: English-only policy and identical English specification copies.
- `dc638a1`: English UI and corresponding assertions.

These are completed slices, not M1 sign-off. Dark/Light and new fonts were not yet implemented when this handoff was written.

## Preserve current worktree

Uncommitted T4 command wiring exists in `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs`, `src-tauri/Cargo.toml` and `Cargo.lock`. Its last Developer run reported six gates and 8 frontend tests passing; it still needs its own focused commit and review. Do not mix unrelated backend code into a theme/docs commit or overwrite it.

English cleanup edits are already present across AGENTS, core error comments, the split-UTF8 test and module documents. Inspect `git status`/diff before editing. Do not repeat completed translations or reset the worktree.

## Prepared files outside the repository

Codex prepared these to avoid two simultaneous branch writers; the Developer can copy them into the repository:

- `D:\DevTools\Temp\HANDOFF.en.md` -> `docs/HANDOFF.md`.
- `D:\DevTools\Temp\checkpoint-handoff.en.md` -> `docs/modules/M1/checkpoint-handoff.md` (the latter may already be copied; inspect first).
- `D:\DevTools\Temp\AI_TUTOR_SPEC.en.md`: already copied to root and canonical spec by `6f22b71`. Both tracked copies have SHA-256 `E0BF3C3B41DD9D7F82061DFDCA213686BF05DF4D28E64E4172958C4F7A8B6DE7`.
- `D:\DevTools\Temp\ai-tutor-fonts`: official Inter/Source Serif font files and both license files. Copy these to local font assets and record provenance.

Font bundle:

| File | Size | SHA-256 |
| --- | --- | --- |
| `InterVariable.woff2` | 352240 bytes | `693B77D4F32EE9B8BFC995589B5FAD5E99ADF2832738661F5402F9978429A8E3` |
| `SourceSerif4Variable-Roman.woff2` | 429100 bytes | `940A76EDA1388DE39D38C8E7A79BF6EA058A387FAEE0A9F33C8D25C6BA05E1BE` |

Include `Inter-LICENSE.txt` and `SourceSerif4-LICENSE.md`. Font magic headers were verified as WOFF2. Official sources: [Inter](https://github.com/rsms/inter), [Source Serif](https://github.com/adobe-fonts/source-serif). Use normal variable weights 100-900 and 200-900 respectively. No italic files were downloaded.

## Recovery and remaining gates

The previous DeepSeek session failed repeatedly with `websocket_connection_limit_reached` / `No response.create frame arrived in time`. A normal resume request also failed. Codex stopped the failed retry and is starting a fresh session in the same existing pane, retaining the same model and all repository files; the old session history remains available. Do not modify global provider configuration, credentials, models or other panes to work around this.

Load tools/cache/temp/model paths from [environment.md](environment.md), all on D except approved mandatory shared Microsoft components. The existing native dev process may still be running; identify ownership before stopping any process. Do not kill user processes. No headed mouse/keyboard input is authorized merely for testing.

After the requested UI/language work: complete remaining M1 live inference/performance evidence, CI, English walkthrough and independent review. Deterministic tests must not depend on live Ollama. Final acceptance and sign-off remain with the Owner; do not start M2.
