# M1 developer build report

Developer and QA executor: DeepSeek V4.1 Flash 1017.
Coordinator and independent reviewer: Codex.
Date: 2026-12-08.
Branch: `main` (Owner-authorized M1 exception).
Baseline checkpoint: `f24d4c2`.

This report records what was actually implemented and verified. It is not M1 sign-off and
does not claim backend, live inference or performance work that has not run.

## Current state

| Task | Scope | Status | Commit |
| --- | --- | --- | --- |
| T1 | Tauri 2 + React + TypeScript + Vite scaffold | Implemented; native shell launched | `6c87376` (checkpoint) |
| T2 | Local SQLite storage, migrations, constraints, WAL, FTS5 | Implemented; deterministic tests pass | `af163be` |
| T3 | `LlmClient` and Ollama adapter | Not started | — |
| T4 | Tauri commands and diagnostics UI | UI shell implemented; commands not registered | `1aaf672` |
| T5 | Local inference performance measurement | Not started; NOT RUN | — |
| T6 | Windows PR CI | Not started | — |
| T7 | README, measurement record, English walkthrough | Pending | — |

## Environment actually used

- Windows, repository at `D:\Dongphh\AI-Tutor`.
- Rust/Cargo `1.100.1`, rustfmt `1.11.0`, clippy `0.1.100`, executed with
  `CARGO_HOME=D:\DevTools\Rust\cargo` and `RUSTUP_HOME=D:\DevTools\Rust\rustup`.
- Node `24.16.0`, npm `11.15.0`; npm cache at `D:\DevTools\Caches\npm`.
- Ollama `0.40.21` responded on `http://127.0.0.1:11434`.
- `GET /api/tags` returned one installed model, `qwen3.5:4b`, digest
  `d8b0f5e9760cd1682034f292d7ef72ec46f432149be0df7574bf2d6e92e38c04`,
  size `3324173934` bytes. No model was downloaded by this work.
- Build temporary files were directed to `D:\DevTools\Temp`.

## T2: SQLite storage

Commit `af163be` (`feat(db): initialize local sqlite storage`).

The restored T2 draft was repaired before verification:

- `Database` now derives `Debug`, fixing the `expect_err` test compilation errors.
- The connection-path test uses the actual `Option<&str>` contract instead of
  `Path::to_path_buf`.
- The schema version is read and rejected before enabling WAL. Enabling WAL writes the
  file header, so the previous order could modify a database it must leave untouched.
- Added `newer_schema_with_different_journal_mode_is_not_modified`, which switches a
  database to the `DELETE` journal mode, records the file bytes, expects
  `DB_SCHEMA_UNSUPPORTED`, and asserts the bytes are unchanged.

Implemented behavior:

- Six spec tables with typed constraints, foreign keys, unique document hash and nullable
  chunk page/heading/embedding.
- Busy timeout, per-connection foreign keys, requested WAL with returned-mode check, and a
  real FTS5 virtual-table match probe.
- Database path resolution from `TUTOR_DB_PATH`, including empty-value rejection and
  relative-path handling.
- Typed errors for open failure, corruption, busy/locked files and newer schemas.

Evidence: `cargo test -p tutor-core` passed 24 tests, 0 failed. It covers reopening,
transactional migration, constraints, FTS5, corruption preservation, busy locking,
override paths and the newer-schema no-modification regression.

## T4 UI shell

Commit `1aaf672` (`feat(ui): add dark foundation diagnostics shell`).

The approved visual contract is saved in [ui-design.md](ui-design.md), including the
Owner's navy/monospace refinement. The independent shell review is recorded in
[ui-handoff.md](ui-handoff.md).

Implemented:

- Deep-navy shell with 48px activity rail, workspace sidebar, central area, right
  inspector, compact header and status bar. Cascadia Code/Cascadia Mono/Consolas stack,
  no external font or UI dependency.
- Local view switching for Overview / Connection check / Settings with `aria-current`.
- Real sidebar and inspector toggles with `aria-expanded`; at small widths closed drawers
  are translated fully off-screen with `visibility: hidden`, so they do not overlay the
  rail. No automated Tab-order or focus-movement test exists.
- Approved `qwen3.5:4b` / `qwen3.5:9b` model selection and exact installed-name matching.
- Typed invoke wrappers for `get_database_health`, `get_ollama_status` and
  `run_llm_diagnostic`.
- Pending/error/result states, whitespace-preserving diagnostic output, measured metrics
  only, and plain-text metrics with unavailable fields labeled.
- Missing Tauri commands map to a neutral `CORE_UNAVAILABLE` state. They are not reported
  as database corruption or an unreachable Ollama service.

Frontend tests: 6 passed in 1 file. They cover view switching, panel toggles, diagnostic
loading then result, safe English error guidance without raw upstream text, neutral
core-not-ready behavior and exact model matching.

## Native visual evidence

| Size | Path | Capture |
| --- | --- | --- |
| 720x480 | [evidence/ui-720x480.png](evidence/ui-720x480.png) | Codex native capture, final shell |
| 960x640 | [evidence/ui-960x640.png](evidence/ui-960x640.png) | Developer native capture, final shell |
| 1440x900 | [evidence/ui-1440x900.png](evidence/ui-1440x900.png) | Codex native capture, final shell |

Vite responded HTTP 200 at `http://localhost:1420/` before the native launches. The
existing debug executable loaded that live page; the window title was `AI Math Tutor`.
The app was stopped after capture.

Visible result at these sizes: navy background, monospace text, clean activity rail,
three-column readiness cards, no horizontal overflow, right inspector hidden at 960 and
720 with a real toggle, and sidebar collapsed at 720 while the central view remains usable.
The first startup state was neutral "Not ready" while the backend commands were not yet
registered. Later T4 command wiring shows real schema/model/Ollama readiness; live
inference remains a separate check.

Limitations: the Windows UIA tree exposed the WebView but not its inner content, so inner
accessibility content was not manually verified. Automated tests cover view/panel
switching and status/result/error states, not Tab order or focus movement. Focus CSS was
reviewed, but full keyboard traversal and screen-reader content were NOT manually
verified. This is why the shell verdict is scoped and not an M1 completion claim.

## Quality gates actually run

Command: `2026-12-08`, log at `D:\DevTools\Logs\M1-ui-gates-20261208.txt`.

| Command | Result | Actual summary |
| --- | --- | --- |
| `cargo fmt --all -- --check` | PASS | Exit 0, no diff |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS | Exit 0 |
| `cargo test --workspace` | PASS | 24 tutor-core tests, 0 failed |
| `npm run lint` | PASS | Exit 0 |
| `npm run typecheck` | PASS | Exit 0 |
| `npm test` | PASS | 1 file, 6 tests |
| `npm run build` | PASS | Vite 7.3.8, 34 modules, built in 877ms |

`npm test` is additional to the six prescribed gates.

## Explicitly NOT RUN or incomplete

- T3 `LlmClient` trait, fake client and Ollama adapter: not implemented.
- T4 Tauri command registration and real backend wiring: not implemented. The shell
  therefore cannot perform a working database health check or Ollama diagnostic.
- Live model generation and a real desktop diagnostic: NOT RUN.
- Token/second, first-content latency and sampled RAM: NOT RUN.
- Windows PR CI: not created.
- README, English walkthrough and final QA test report: pending.
- Failure-path matrix FP-01..FP-08 is planned but not executed for the LLM paths.

## Next work

1. Implement T3 with a deterministic fake client and local mock HTTP server, including
   NDJSON split boundaries, terminal-frame requirement, timeout/retry ceiling, error
   mapping and metrics arithmetic.
2. Register the three Tauri commands and wire the shell to real backend results.
3. Run the live `qwen3.5:4b` smoke test and measure tokens/second, first-content latency
   and sampled RAM with the repository script.
4. Add Windows PR CI and finish T7 documentation.
5. Hand off to Codex for independent review; Owner retains final sign-off.
