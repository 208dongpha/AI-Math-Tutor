# M1: independent test plan

Status: active test plan; execution evidence belongs in `test-report.md`.
Author: QA (historical Gemini assignment; the Owner later assigned QA execution to DeepSeek).
Branch: `main` (Owner-authorized M1 exception).
Sources: [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md), [AGENTS.md](../../../AGENTS.md), [design.md](design.md), [design-approval.md](design-approval.md).

## 1. Test classification: deterministic vs. live checks

| Category | Scope | Ollama / Network dependency | Execution gate |
| --- | --- | --- | --- |
| **Deterministic checks** | Rust unit/integration tests (`tutor-core`, `src-tauri`), SQLite migrations/constraints/FTS5/corruption, fake `LlmClient`, local mock HTTP server for Ollama protocol, frontend lint/typecheck/build/unit tests, static boundary checks, CI workflow validation. | **None.** Must pass with Ollama stopped or uninstalled and no internet access. | Mandatory for `BUILD` exit and PR CI. |
| **Live desktop & Ollama checks** | Tauri 2 Windows desktop launch, UI state transitions with real Ollama service (stopped, missing model, running with `qwen3.5:4b` / `qwen3.5:9b`), live diagnostic run, and local RAM/latency/throughput sampling. | **Requires local Windows desktop + local Ollama (`http://127.0.0.1:11434`)** and installed model(s). | Mandatory for `M1-AC1`, `M1-AC4` (live smoke), and `M1-AC5`. If Ollama or models are absent on the test host, mark live items `NOT RUN` with exact reason; never fabricate metrics. |

## 2. Acceptance criteria and verification matrix

### M1-AC1: Tauri 2, React, TypeScript and Vite app opens on Windows

- **Type:** Deterministic build + Live desktop check.
- **Planned commands & manual steps:**
  1. Confirm `Cargo.toml` and `package.json` lock Tauri `2.x` (not 3.0 alpha) and `crates/tutor-core/Cargo.toml` has no dependency on `tauri`.
  2. Stop Ollama (or verify `http://127.0.0.1:11434` is unreachable).
  3. Launch the desktop application via `cargo build --workspace` / `npm run tauri dev` (or built Windows executable under `src-tauri/target/`).
  4. Verify a native Windows Tauri desktop window opens (a standalone Vite browser tab is insufficient) and renders English status text explaining that Ollama is unreachable without crashing.
  5. Launch with an invalid/unwritable `TUTOR_DB_PATH` and confirm the desktop window still opens and displays an English database error state.
- **Pass criteria:** Native Tauri 2 window opens on Windows both with and without Ollama or a valid database; all user-facing text is in English; no fabricated mastery or exercise data is shown.

### M1-AC2: SQLite initializes and reopens the same file with WAL, foreign keys and FTS5 available

- **Type:** Deterministic (`cargo test -p tutor-core`).
- **Planned commands & checks:**
  1. Run `cargo test -p tutor-core -- db` against temporary file databases (not `:memory:` alone, so file reopening and WAL persistence are tested).
  2. Verify `Database::open` and `Database::health()` confirm:
     - `journal_mode` returns `"wal"` (case-insensitive check).
     - `PRAGMA foreign_keys` is enabled per connection (`1`).
     - `fts5` is `true` (verified via temporary virtual table creation and a `MATCH` query).
     - Initial DDL and `PRAGMA user_version` execute atomically in a single transaction.
  3. Verify all six required tables and columns from Spec Section 11 exist:
     - `attempts(id, concept_id, exercise, answer, verdict, evidence, hint_level, error_ids, created_at)`
     - `mastery(concept_id, probability, updated_at)`
     - `mastery_events(id, attempt_id, concept_id, prior, posterior, param_version)`
     - `sessions(id, state, concept_id, wrong_count, probe_count, updated_at)`
     - `documents(id, name, hash)`
     - `chunks(id, document_id, page, heading, text, embedding)`
     - Verify no extra `concepts` SQL table or seeded learner records exist.
  4. Verify schema constraints:
     - `mastery.probability`, `mastery_events.prior`, and `mastery_events.posterior` reject values `< 0.0` or `> 1.0`.
     - `attempts.hint_level`, `sessions.wrong_count`, and `sessions.probe_count` reject negative values (`< 0`).
     - `documents.hash` enforces `UNIQUE`.
     - Foreign keys enforce `mastery_events.attempt_id -> attempts.id` and `chunks.document_id -> documents.id`.
     - `chunks.page`, `chunks.heading`, and `chunks.embedding` (BLOB) accept `NULL`.
  5. Verify reopening the same file preserves inserted rows and `schema_version`.
  6. Verify `resolve_database_path`:
     - Uses `TUTOR_DB_PATH` when non-empty (resolving relative paths against working directory).
     - Returns `INVALID_CONFIG` (`ConfigError`) when `TUTOR_DB_PATH` is explicitly set to `""` (empty/whitespace).
     - Defaults to `<local_app_data>/ai-math-tutor/tutor.sqlite3` when unset.

### M1-AC3: Core LLM behavior works through `LlmClient` with a fake implementation

- **Type:** Deterministic (`cargo test -p tutor-core`).
- **Planned commands & checks:**
  1. Run `cargo test -p tutor-core -- llm` with no Ollama process running.
  2. Verify fake `LlmClient` implementations exercise:
     - `available_models()` returning fake `ModelInfo { name, digest }` lists and simulated `OLLAMA_UNAVAILABLE` errors.
     - `generate(GenerationRequest)` returning deterministic `GenerationResult { text, metrics }` and simulated errors (`MODEL_MISSING`, `LLM_TIMEOUT`, `LLM_PROTOCOL_ERROR`, `LLM_REQUEST_FAILED`).
- **Pass criteria:** Core consumers compile and pass all tests against `trait LlmClient` without network I/O.

### M1-AC4: Rust calls a locally installed Ollama model; React never calls Ollama directly

- **Type:** Deterministic boundary/mock HTTP checks + Live Ollama smoke test.
- **Planned commands & checks:**
  1. **Static boundary audit:** Search `src/` for `11434`, `localhost`, `127.0.0.1`, `/api/tags`, `/api/chat`, `fetch(`, `XMLHttpRequest`, or any Ollama client library. Confirm React communicates exclusively through Tauri `invoke` (`get_database_health`, `get_ollama_status`, `run_llm_diagnostic`).
  2. **Endpoint lock audit:** Confirm Rust Ollama adapter targets fixed `http://127.0.0.1:11434` and disables cross-host redirects.
  3. **Deterministic mock HTTP adapter tests (`cargo test -p tutor-core`):**
     - `GET /api/tags` parses model names and digests; checks exact match for `qwen3.5:4b` or `qwen3.5:9b` without silent substitution or auto-download.
     - `POST /api/chat` sends `stream: true` and decodes NDJSON across arbitrary TCP chunk boundaries, including multi-byte UTF-8 characters (for example, `café`) split across chunks.
     - Ignores empty frames, headers, and thinking-only frames when latching `first_text_ms`; latches on the first non-empty `message.content`.
     - Requires terminal `done: true` and computes `tokens_per_second = eval_count * 1_000_000_000 / eval_duration`.
  4. **Live smoke test (when Ollama + `qwen3.5:4b` are installed):**
     - Start Ollama (`ollama serve`), verify `ollama list` shows `qwen3.5:4b`.
     - Trigger `get_ollama_status` and `run_llm_diagnostic` for `qwen3.5:4b` from the app/command boundary.
     - Verify non-empty response text and populated `GenerationMetrics`.

### M1-AC5: Tokens/second, time to first response content and sampled peak RAM are recorded

- **Type:** Deterministic metric calculation tests + Live benchmark run.
- **Planned commands & checks:**
  1. **Deterministic metric tests (`cargo test -p tutor-core -- metrics`):**
     - Verify `eval_count * 1_000_000_000 / eval_duration` precision.
     - Verify missing `eval_count`/`eval_duration` or `eval_duration == 0` yields `tokens_per_second: None` rather than `NaN`, `inf`, or panic.
     - Verify retry accounting: `attempts == 2` on a single retry, partial text from attempt 1 is discarded, and `first_text_ms` / `total_ms` are measured monotonically from the start of attempt 1.
  2. **Live measurement check:**
     - Run the diagnostic against local Ollama (`qwen3.5:4b`, and `qwen3.5:9b` if installed) while executing the repository's local RAM sampling script.
     - Verify the recorded benchmark report contains all required evidence fields (Section 4 below), reports app process tree peak working set and Ollama runner peak working set separately, and states measurement limitations (e.g., shared pages, Rust receipt vs. browser paint).

### M1-AC6: All six prescribed quality checks pass and run in PR CI

- **Type:** Deterministic quality gates + CI configuration check.
- **Planned commands:**
  ```powershell
  cargo fmt --all -- --check
  cargo clippy --workspace --all-targets -- -D warnings
  cargo test --workspace
  npm run lint
  npm run typecheck
  npm run build
  ```
- **Additional checks:**
  1. Inspect `.github/workflows/ci.yml` to verify all six commands run on Windows pull requests using committed `Cargo.lock` and `package-lock.json`, without requiring a live Ollama server.
  2. Audit production Rust code in `crates/tutor-core/src` and `src-tauri/src` to confirm no `.unwrap()` or `.expect()` is used on runtime input.
  3. Confirm `npm run lint`, `npm run typecheck`, and `npm run build` execute real tools (`eslint`/`tsc`/`vite build`) and are not placeholder scripts.

### M1-AC7: The Owner can run and explain M1

- **Type:** Manual documentation and walkthrough verification.
- **Planned steps:**
  1. Verify `docs/modules/M1/walkthrough.md` exists, is written in English, and covers all 7 mandatory sections from `AGENTS.md` Section 9:
     - `## What this module does` (3-5 sentences, plain English)
     - `## How it works` (Mermaid diagram)
     - `## Main files`
     - `## Technical decisions`
     - `## How to run and verify`
     - `## Limits and remaining issues`
     - `## Possible interview questions` (3-5 Q&As)
  2. Verify `README.md` setup instructions and documented commands match the actual workspace scripts, environment variables (`TUTOR_DB_PATH`), and error codes.

## 3. Mandatory failure-path test matrix

Every failure path must return a structured error `{ code, message }` at the Tauri command boundary, map to clear English instructions in the UI, and never panic, delete user files, or leak raw stack traces/upstream bodies.

| ID | Failure scenario | Setup / Trigger | Expected error code & behavior |
| --- | --- | --- | --- |
| **FP-01** | **Ollama service stopped / unreachable** | Stop Ollama process (`http://127.0.0.1:11434` closed); call `get_ollama_status` and `run_llm_diagnostic`. | Connection times out or refuses within 3s budget; `run_llm_diagnostic` retries at most once (`attempts <= 2`) and returns `OLLAMA_UNAVAILABLE`; UI displays English guidance to start Ollama. |
| **FP-02** | **Selected model missing** | Ollama running, but requested model (`qwen3.5:4b` or `qwen3.5:9b`) is absent from `/api/tags`. | Returns `MODEL_MISSING` immediately with **zero retries** (`attempts == 1`); does not silently substitute another installed model or trigger a model pull; UI shows English instruction (e.g., `ollama pull qwen3.5:4b`). |
| **FP-03** | **Malformed NDJSON / truncated stream / HTTP 200 error frame** | Mock HTTP server returns: (a) invalid JSON line, (b) EOF before `done: true`, or (c) HTTP 200 frame containing `{"error": "..."}`. | Returns `LLM_PROTOCOL_ERROR` (or `LLM_REQUEST_FAILED` for upstream error object); partial output is never returned as a valid `GenerationResult`. |
| **FP-04** | **Transient 5xx / timeout and retry ceiling** | Mock HTTP server returns HTTP 500 or stalls past deadline on attempt 1, then succeeds (case A) or fails again (case B). | Case A: succeeds with `attempts == 2`, partial attempt-1 text discarded. Case B: fails after at most 1 retry (`attempts == 2`) with `LLM_REQUEST_FAILED` or `LLM_TIMEOUT`. |
| **FP-05** | **Invalid / oversized / overlapping diagnostic input** | Pass unsupported model name, empty prompt, prompt exceeding documented byte limit, or trigger two concurrent `run_llm_diagnostic` requests. | Rejects invalid/oversized input with `INVALID_INPUT` (`attempts == 0` or no upstream call); prevents overlapping diagnostic runs cleanly. |
| **FP-06** | **Corrupted SQLite file** | Write non-SQLite random bytes to a temporary file and pass its path to `Database::open` / `TUTOR_DB_PATH`. | Returns `DB_CORRUPT`; **does not** delete, truncate, or overwrite the corrupted file; UI opens and shows an English error message. |
| **FP-07** | **Unsupported newer SQLite `user_version`** | Set `PRAGMA user_version = 999` on a valid SQLite file and reopen with `Database::open`. | Returns `DB_SCHEMA_UNSUPPORTED`; preserves existing file and data untouched. |
| **FP-08** | **Locked / busy SQLite database or empty `TUTOR_DB_PATH`** | (a) Hold an exclusive write lock on the DB file past the busy timeout; (b) set `TUTOR_DB_PATH=""`. | (a) Returns `DB_BUSY` after bounded timeout without hanging the UI thread; (b) returns `INVALID_CONFIG`. |

## 4. Evidence fields required in `docs/modules/M1/test-report.md`

When QA executes this plan after `BUILD`, `docs/modules/M1/test-report.md` must record:

1. **Test metadata:**
   - Tested commit SHA (`git rev-parse HEAD`) and branch (`feat/m1-foundation`)
   - Test execution timestamp (UTC) and QA agent identifier
   - Host environment: OS version, CPU model, installed physical RAM, GPU presence/mode, `rustc --version`, `cargo --version`, `node --version`, `npm --version`, `ollama --version`
2. **Per-criterion verdict table (`M1-AC1` .. `M1-AC7` and `FP-01` .. `FP-08`):**
   - `Status`: `PASS`, `FAIL`, or `NOT RUN` (with explicit reason if `NOT RUN`)
   - `Command / Steps`: exact command or manual procedure executed
   - `Actual Output`: verbatim terminal output, test summary, or observed UI state
3. **Live performance & RAM measurement record (`M1-AC5`):**
   - Model name and exact `/api/tags` digest
   - Fixed diagnostic prompt, seed, temperature/thinking settings, and cold vs. warm run state
   - CPU vs. GPU execution mode reported by Ollama (`ollama ps` / runner logs)
   - `first_text_ms`, `total_ms`, `output_tokens` (`eval_count`), `generation_duration_ns` (`eval_duration`), `tokens_per_second`, and `attempts`
   - Baseline RAM, sampling interval (ms), RAM metric used (e.g., Working Set), **App process tree peak RAM (MB)**, and **Ollama runner peak RAM (MB)** reported separately (noting shared-page limitations)
4. **Defect log (if any failure occurs):**
   - Mandatory format from `AGENTS.md` Section 8:
     `ID, severity (blocker | major | minor), steps, expected, actual, commit`
