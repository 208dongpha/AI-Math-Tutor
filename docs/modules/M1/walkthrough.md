# M1: Foundation

## What this module does

M1 builds the local foundation of AI Math Tutor: a Tauri 2 desktop window, a React
interface, a Rust core, SQLite storage and a Rust client for a local Ollama model. It can
open without Ollama, explain a missing service or model in English, run one bounded
diagnostic request, display real measured timings and render mathematical notation with
KaTeX. It deliberately does not implement math grading, practice, learner modelling,
retrieval or the MCP server; those are later modules. The same deterministic tests and
Windows CI checks run without a live model.

## How it works

```mermaid
flowchart LR
    UI["React UI\nApp.tsx / MathText"] -->|Tauri invoke| CMD["Tauri commands\ncommands.rs"]
    CMD --> CORE["tutor-core\nrun_diagnostic / OllamaClient"]
    CMD --> DB["SQLite\nDatabase::open / health"]
    CORE -->|HTTP 127.0.0.1:11434| OLLAMA["Local Ollama\nqwen3.5:4b"]
    OLLAMA -->|NDJSON stream| CORE
    CORE -->|text + metrics| CMD
    CMD --> UI
    UI -->|KaTeX| MATH["Visual math + MathML"]
```

The webview never calls Ollama directly. `run_llm_diagnostic` validates the approved
model, asks the adapter for installed models, sends one fixed prompt with `think: false`
and returns either a typed `{ code, message }` error or a `GenerationResult` with text and
measured metrics. The database opens once behind managed state; errors keep the window
usable.

## Main files

| Path | Purpose |
| --- | --- |
| `src/App.tsx` | Views, readiness, diagnostic controls, themes, window controls and result rendering |
| `src/components/MathText.tsx` | Bounded KaTeX rendering with MathML and literal fallback |
| `src/math.ts` | Delimiter scanner for `\(...\)`, `\[...\]`, `$...$` and `$$...$$` |
| `src/theme.ts`, `index.html` | Dark/Light theme resolution and pre-paint application |
| `src/styles.css` | Monochrome tokens, cardless layout, typography and math layout |
| `src-tauri/src/commands.rs` | Thin Tauri commands and managed state |
| `src-tauri/src/lib.rs` | Window setup and command registration |
| `crates/tutor-core/src/llm.rs` | `LlmClient`, Ollama adapter, retries, NDJSON parsing and metrics |
| `crates/tutor-core/src/db.rs` | SQLite schema, WAL, FTS5, constraints and typed database errors |
| `crates/tutor-core/src/config.rs` | `TUTOR_DB_PATH` resolution |
| `crates/tutor-core/tests/llm_mock.rs` | Deterministic local mock-HTTP adapter tests |
| `scripts/measure-m1-ram.ps1` | Working-set sampler for the app tree and Ollama runner |
| `.github/workflows/ci.yml` | Windows pull-request/main quality workflow |
| `docs/modules/M1/performance.md` | Measured T5 record and limitations |
| `docs/modules/M1/test-report.md` | Acceptance and failure-path evidence |

## Technical decisions

- **Rust owns the boundary.** React invokes three Tauri commands; the adapter, validation,
  retries, timeouts and error mapping live in `tutor-core`. This keeps the UI thin and
  makes the protocol testable with a local mock server.
- **Loopback only.** The endpoint is fixed at `http://127.0.0.1:11434`; redirects are
  disabled and no cloud service is used. A missing service is an error, not a fallback.
- **Bounded generation.** The prompt is fixed and non-sensitive, seed 42, temperature 0,
  `num_predict` 256 and one retry. `think: false` was added after the approved qwen3.5
  models spent the whole token budget on hidden thinking and returned no visible text.
- **Typed errors at the edge.** Stable codes such as `OLLAMA_UNAVAILABLE`,
  `MODEL_MISSING`, `DB_CORRUPT` and `LLM_PROTOCOL_ERROR` map to English guidance; raw
  upstream bodies, prompts and stack traces never reach the webview.
- **SQLite is conservative.** One connection behind a mutex, a bounded busy timeout, WAL
  requested and verified, foreign keys per connection, an FTS5 probe and no silent reset
  of a newer schema. A corrupt file is reported and left untouched.
- **Math is presentation, not verification.** KaTeX 0.19.1 renders only explicitly
  delimited formulas with `trust: false`, bounded input/count/expansion/size, accessible
  MathML and literal fallback. It does not decide whether the mathematics is correct.
- **The interface is deliberately small.** Dark/Light monochrome themes, Inter for UI,
  Source Serif 4 for reading, Cascadia for technical text, cardless content and a frameless
  window with larger native controls. Wide windows show one labeled navigation sidebar;
  compact windows replace the duplicate icon rail with a logo button that opens the view
  drawer. No fake chat or practice data is shown.
- **Tests do not need Ollama.** A local mock HTTP server exercises NDJSON boundaries,
  malformed streams, timeouts, retries, missing models and the request body; live
  measurement is a separate, labelled activity.

## How to run and verify

Requirements: Windows 10/11 with WebView2, Node 24, stable Rust with `rustfmt` and
`clippy`, and Ollama 0.40+ with `qwen3.5:4b` installed.

```powershell
npm ci
npm run tauri -- dev
```

Run the deterministic gates. On a clean checkout, install dependencies and build the
frontend first because the Tauri Rust build embeds `dist`:

```powershell
npm ci
npm run build
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
npm run lint
npm run typecheck
npm test
powershell -ExecutionPolicy Bypass -File scripts\measure-m1-ram.ps1 -SelfTest
```

Expected at the time of this walkthrough: 53 Rust tests, 58 frontend tests in 6 files, a
successful Vite build and the sampler self-test message. The Windows workflow runs the
same checks in CI with the frontend build before Rust.

Live diagnostic:

1. Start Ollama and confirm `ollama list` shows `qwen3.5:4b`.
2. Open the app, keep `qwen3.5:4b` selected and select **Run diagnostic**.
3. The result shows the model text and measured output tokens, generation time, rate,
   first-text time, total time and attempts. The RAM helper can sample the app tree and
   the Ollama runner while the request runs.

Database override:

```powershell
$env:TUTOR_DB_PATH = 'D:\data\tutor.sqlite3'
npm run tauri -- dev
```

An empty value is a configuration error; a corrupt file or an unwritable location keeps
the window open with an English error.

## Limits and remaining issues

- M1 only: no math checker, practice loop, learner model, retrieval, image input, MCP or
  final packaging. The README features beyond M1 describe the target design.
- Live performance was measured on one laptop with mixed 50%/50% CPU/GPU execution.
  CPU-only validation is NOT RUN, and the figures are not a hardware benchmark.
- Historical T5 figures used the earlier diagnostic prompt; the current prompt requests
  LaTeX delimiters, so new numbers are not directly comparable.
- KaTeX renders supplied LaTeX but does not verify mathematical correctness. Unsupported
  or malformed expressions fall back to literal text.
- Manual screen-reader traversal and full keyboard traversal across every OS dialog were
  not fully verified; basic Tab focus was checked in the running webview.
- Native behavior is verified on Windows with WebView2; other platforms were not tested.
- Owner final acceptance and module sign-off are still required. This document is not a
  claim that M1 is DONE.

## Possible interview questions

1. **Why is the Ollama call in Rust rather than React?**
   Rust owns validation, timeouts, retries, protocol parsing, metrics and typed errors,
   and the webview only invokes a small Tauri command. This makes the boundary testable
   without a browser and prevents the UI from depending on Ollama directly.

2. **How do you test a streaming model without a real model?**
   A local mock HTTP server serves controlled NDJSON chunks, including splits inside
   UTF-8 characters, malformed lines, missing terminal frames and transient 500s. The
   tests assert exact error codes, retry counts, first-text timing and token arithmetic.

3. **What happens if Ollama is missing or the selected model is not installed?**
   The adapter distinguishes an unreachable service from a reachable service missing the
   model. The UI shows `OLLAMA_UNAVAILABLE` or `MODEL_MISSING` guidance and disables the
   diagnostic when the selected model is not installed; it never downloads or substitutes
   a model silently.

4. **Why does the app send `think: false`?**
   The approved qwen3.5 model advertises thinking with a default of on. With the bounded
   256-token diagnostic it produced no visible content, so the adapter disables thinking
   after checking the model capability. A request-body test prevents the setting from
   regressing.

5. **What does the math renderer guarantee?**
   It guarantees bounded, escaped rendering of explicitly delimited LaTeX with MathML and
   a literal fallback for malformed input. It does not guarantee that the formula is
   mathematically correct or that arbitrary TeX is supported.
