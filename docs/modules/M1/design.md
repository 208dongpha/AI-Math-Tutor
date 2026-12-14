# M1: foundation design

Status: proposed; Tech Lead approval is required before BUILD.
Author: Codex, Architect and Reviewer.
Branch: `feat/m1-foundation`.
Source: [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md), sections 2, 3, 11, 13, 14 and 15.

## 1. Scope and acceptance

M1 establishes a Windows desktop application, local storage, a testable LLM boundary and an Ollama connection. It must open without Ollama and explain connection failures in English (the Owner's later English-only policy supersedes the original Vietnamese copy requirement). Live performance evidence must come from actual requests.

| ID | Observable result | Required evidence |
| --- | --- | --- |
| M1-AC1 | A Tauri 2, React, TypeScript and Vite app opens on Windows. | Desktop launch steps, actual result and commit in the QA report. A Vite page alone is insufficient. |
| M1-AC2 | SQLite initializes and reopens the same file with WAL, foreign keys and FTS5 available. | Temporary file database tests for migrations, reopening, persistence, FTS5 and corruption. |
| M1-AC3 | Core LLM behavior works through `LlmClient` with a fake implementation. | Deterministic tests without a running Ollama service. |
| M1-AC4 | Rust calls a locally installed Ollama model; React never calls Ollama directly. | Mock HTTP tests and a separately identified real model smoke test. |
| M1-AC5 | Tokens/second, time to first response content and sampled peak RAM are recorded. | Real run report with machine, model digest, prompt, settings, CPU/GPU mode and measurement limitations. |
| M1-AC6 | All six prescribed quality checks pass and run in PR CI. | Commands, actual output and CI result; unavailable checks are NOT RUN. |
| M1-AC7 | The Owner can run and explain M1. | Accurate English module walkthrough and setup instructions. |

Math grading, exercises, BKT, diagnosis, tutoring sessions, document ingestion, embeddings, vision, MCP and a functional CLI remain in their assigned modules. Do not add their dependencies or placeholder implementations in M1.

## 2. Structure and dependencies

```text
Cargo.toml                  workspace: tutor-core and src-tauri
Cargo.lock                  committed Rust dependency resolution
package.json                React, Vite and required npm scripts
package-lock.json           committed npm dependency resolution
crates/tutor-core/src/
  lib.rs
  config.rs                 local model and database configuration
  error.rs                  typed boundary errors
  db.rs                     connections and schema migrations
  llm.rs                    LlmClient, request/result types, Ollama adapter
  metrics.rs                measured generation statistics
src-tauri/src/              startup, managed state and thin commands
src/                        English foundation/settings view
.github/workflows/ci.yml    Windows PR quality checks
docs/modules/M1/            design, approval, QA and review evidence
docs/modules/M1/walkthrough.md  Developer's English walkthrough
```

Use Tauri 2.x only. Use `rusqlite` with bundled SQLite for a consistent database engine and verify FTS5 by test. HTTP and JSON decoding belong in Rust; use `reqwest`, `serde`, `serde_json` and Tauri's async runtime where possible. Avoid a separate Ollama SDK, ORM, service framework or database pool.

The Developer must verify current stable dependency versions, toolchain requirements and exact APIs against official documentation before installing, then commit both lockfiles. Explain dependencies in their commit bodies. This proposal does not assert untested compatibility.

## 3. Configuration

The following are proposed choices for approval, not existing settings:

- `TUTOR_DB_PATH`: optional explicit database file shared by entry points. An empty explicit value is an error. Otherwise use the OS local application data directory, a fixed `ai-math-tutor` subdirectory and `tutor.sqlite3`. Resolve this in core so M8's CLI can use the same rule. Resolve relative overrides against the working directory.
- Ollama address: `http://127.0.0.1:11434`, fixed in M1. Do not add remote endpoint configuration or follow redirects to another host.
- Default model: `qwen3.5:4b`. The screen may select installed `qwen3.5:4b` or `qwen3.5:9b`, for the app session. Check the exact installed name; do not download or substitute models silently.
- Connection timeout: 3 seconds. Each generation attempt has a 120-second deadline. Retry at most once for a connection interruption, timeout or transient HTTP 5xx response. Never retry invalid input or a missing model.

Do not commit learner text, databases, environment files, model files or private benchmark inputs. No application request may send learner data to cloud services.

## 4. Core interfaces

These signatures express the proposed contract. The Developer chooses the smallest compiled Rust representation preserving it. Prefer static dispatch and native async traits; add boxed futures or an async-trait dependency only if actual runtime dispatch requires them.

```text
resolve_database_path(override_path: Option<PathBuf>) -> Result<PathBuf, ConfigError>
Database::open(path: &Path) -> Result<Database, DbError>
Database::health() -> Result<DatabaseHealth, DbError>

trait LlmClient: Send + Sync
  available_models() -> async Result<Vec<ModelInfo>, LlmError>
  generate(request: GenerationRequest) -> async Result<GenerationResult, LlmError>

GenerationRequest { model: String, prompt: String }
GenerationResult { text: String, metrics: GenerationMetrics }
GenerationMetrics {
  output_tokens: Option<u64>, generation_duration_ns: Option<u64>,
  tokens_per_second: Option<f64>, first_text_ms: u64,
  total_ms: u64, attempts: u8
}
DatabaseHealth { schema_version: u32, journal_mode: String, fts5: bool }
ModelInfo { name: String, digest: String }
```

M1 needs a bounded diagnostic prompt and a complete text response. Parse the upstream stream internally to measure first text; defer chat history, tool calling, image input and tutoring JSON schemas until their modules. No caller may interpret generated text as a math verdict. Fake clients cover success/errors without HTTP; a local mock HTTP server tests the adapter itself.

## 5. Ollama protocol and performance

1. `GET /api/tags` checks connectivity and installed model names/digests. Distinguish an unreachable service from a reachable service missing the selected model.
2. `POST /api/chat` sends messages with `stream: true`. Use a fixed, non-sensitive diagnostic prompt and fixed seed/settings; record them. Check model support before changing thinking options. The approved qwen3.5 models default thinking on; the adapter sends `think: false` after confirming the model advertises that level, so the bounded token budget produces visible content.
3. Decode newline-delimited JSON across arbitrary byte boundaries, including split UTF-8. The first nonempty `message.content` frame determines first-content latency at the Rust boundary. This measures receipt, not browser paint time. Headers, thinking-only output and empty frames do not.
4. Require terminal `done: true`. An upstream error object, including one on HTTP 200, is an error. EOF without completion is a protocol failure.
5. From the final frame calculate tokens/second as `eval_count * 1_000_000_000 / eval_duration`. Missing counters or zero duration produce an absent value. Measure elapsed times with a monotonic clock.
6. On retry, discard partial output from the failed attempt. Measure total time and first-content latency from the original action, including failed-attempt time; record the attempt count.

Bound diagnostic prompt and response sizes with documented limits. Prevent overlapping diagnostics. Run HTTP asynchronously without blocking the webview.

Measure RAM separately with a repeatable local script sampling the app process tree and the Ollama runner. Report their sampled peaks separately, sampling interval, metric such as working set, baseline and cold/warm status. Shared pages can be counted twice; do not call their sum exact physical RAM. Record OS, CPU, installed RAM, versions and whether GPU execution occurred. A test on different hardware is labeled with the hardware actually used. Missing Ollama/model means live performance is NOT RUN.

## 6. SQLite

Use a bounded busy timeout. Enable foreign keys per connection, request WAL and verify the returned mode. Initial DDL and `PRAGMA user_version` changes run in one transaction. Reopening preserves data. An unsupported newer schema returns an error; never reset a database to pass startup.

Create the six tables with the columns in spec section 11. Use integer record IDs, text concept IDs, UTC timestamps and JSON text for structured exercise/answer/verdict/evidence/error data. Chunk page, heading and embedding may be null. An embedding is a nullable BLOB; M6 defines encoding and retrieval.

Enforce probabilities in `[0, 1]`, nonnegative hint/counter fields, unique document hashes and foreign keys from events to attempts and chunks to documents. Do not invent a concept SQL table; concepts are content-owned in M4. Avoid constraints on future session/verdict enum values before their contracts exist.

Test FTS5 using a temporary virtual table and a real match query. Permanent search indexes/triggers belong in M6. M1 supplies storage and transactions; M3/M4 implement and test atomic attempt/mastery updates. Do not seed learner records.

Keep synchronous DB operations short, using a blocking task at the Tauri boundary. Do not hold a DB lock across an LLM await. Corrupt, inaccessible and locked files produce typed errors without deletion or replacement.

## 7. Tauri and UI

| Proposed command | Input | Output |
| --- | --- | --- |
| `get_database_health` | none | `DatabaseHealth` or a typed error |
| `get_ollama_status` | none | reachability, supported installed models and selected-model availability |
| `run_llm_diagnostic` | supported selected model name | `GenerationResult` or a typed error |

Serialize command errors consistently as `{ code, message }`. Use stable English codes and safe English developer messages; map codes to English instructions in React. Proposed codes: `INVALID_CONFIG`, `INVALID_INPUT`, `DB_OPEN_FAILED`, `DB_CORRUPT`, `DB_BUSY`, `DB_SCHEMA_UNSUPPORTED`, `OLLAMA_UNAVAILABLE`, `MODEL_MISSING`, `LLM_TIMEOUT`, `LLM_PROTOCOL_ERROR`, `LLM_REQUEST_FAILED`. Do not expose raw upstream bodies, prompts or stack traces.

The M1 view shows readiness, database status, Ollama/model status, refresh and diagnostic controls with pending/success/failure states. Show metrics only after actual measurement; label unavailable fields. Explain how to start Ollama or obtain the selected model; downloading is an explicit Owner action. Even database failure leaves a usable window with an error message. Do not display fabricated mastery or exercise results.

## 8. Feature tasks and commits

The Developer owns product-code commits and pushes each completed feature after its checks pass. Each task includes relevant tests.

| Task | Proposed Conventional Commit | Verification |
| --- | --- | --- |
| T1 | `build(repo): scaffold tauri and react workspace` | Desktop opens; core has no Tauri dependency; required npm scripts work. |
| T2 | `feat(db): initialize local sqlite storage` | Persistence, transactional migration, constraints, WAL, FTS5, corruption and override-path tests. |
| T3 | `feat(llm): add testable local ollama client` | Fake and mock HTTP tests for tags, stream boundaries, terminal frames, errors, deadlines and retry ceiling. |
| T4 | `feat(tauri): connect foundation diagnostics to desktop ui` | Thin commands; English states; app opens without Ollama. |
| T5 | `feat(core): record local inference performance` | Rate arithmetic, first-content timing, absent metrics, retry accounting and actual local measurements. |
| T6 | `ci(repo): validate rust and frontend on pull requests` | Windows CI runs all six checks with lockfiles and no real Ollama dependency. |
| T7 | `docs(repo): explain m1 foundation and verification` | README setup, real measurement record and English walkthrough match the implementation. |

Run the prescribed quality checks before every push:

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
npm run lint
npm run typecheck
npm run build
```

QA writes `test-plan.md` from the spec and approved design, then records PASS, FAIL or NOT RUN per criterion in `test-report.md` with real output and commit. Reuse the chosen frontend test runner. Missing commands are reported, never replaced with empty passing scripts.

## 9. Risks and handoff

- Inspection on 2026-12-07 found Node/npm on PATH; `cargo`, `rustc` and `ollama` were not found on PATH. This does not prove they are uninstalled. BUILD must check actual locations, MSVC tools and WebView2 before installing missing prerequisites.
- Origin has no branches; the local baseline is `master`. The Owner must establish the default/base branch before opening a module PR. Do not push or rename `main` on the Owner's behalf without authorization.
- The canonical spec is copied unchanged into `docs/spec/`; the root original is retained. Future approved spec edits use the canonical file. Resolve the duplicate with the Owner instead of maintaining divergent specs.
- The Claude Opus 5.5 trial failed with a model/access error. No Tech Lead approval exists. Do not use a substitute model, self-approve or start BUILD as a workaround.
- DeepSeek and Gemini greeting tests established connectivity through OpenCode. They do not change project roles or the current requirement for Owner-mediated file handoffs.

Next: Owner shares this design with the Tech Lead and saves an explicit verdict plus the reviewed commit in `docs/modules/M1/design-approval.md`. Approval moves STATUS to BUILD / Developer; changes requested return it to DESIGN / Architect. Module completion still requires QA, independent review, sign-off and Owner acceptance.

## 10. Official references checked

- [Tauri 2 commands](https://v2.tauri.app/develop/calling-rust/) — frontend/Rust boundary.
- [Ollama chat](https://docs.ollama.com/api/chat) — streaming and final counters/durations.
- [Ollama installed models](https://docs.ollama.com/api/tags) — names and digests.
- [rusqlite 0.43.0 Connection](https://docs.rs/rusqlite/0.43.0/rusqlite/struct.Connection.html) — connections, busy timeout and transactions. Recheck the exact version locked during BUILD.

References support the proposed design; they are not evidence that builds, tests or benchmarks ran.
