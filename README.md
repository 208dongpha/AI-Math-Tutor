# AI Math Tutor

A local-first adaptive math tutor with verified grading. When a student gets stuck, it looks for the **missing prerequisite** and reteaches it using the student's own study material.

> **Status:** M1 foundation, M2 deterministic math checker, M3 Practice and M4 learner
> model are complete; M5 Tutor implementation and final T6 QA are on `main` and await
> independent Codex review and Owner/Tech Lead sign-off (M5 is not `DONE`). M5 adds a
> deterministic offline tutoring loop with prepared hints, rotating diagnosis probes,
> worked-example reteaching, optional default-off local Ollama hint phrasing, Vietnamese
> default / English UI (including localized Tutor authored content and localized Practice
> exercises), and the chat-first Riptide shell. M6 retrieval, M7 image reading and M8 MCP
> remain later modules. See the
> [M1 walkthrough](docs/modules/M1/walkthrough.md),
> [performance record](docs/modules/M1/performance.md),
> [M1 test report](docs/modules/M1/test-report.md),
> [M2 walkthrough](docs/modules/M2/walkthrough.md),
> [M2 test report](docs/modules/M2/test-report.md),
> [M3 walkthrough](docs/modules/M3/walkthrough.md),
> [M3 test report](docs/modules/M3/test-report.md),
> [M4 design](docs/modules/M4/design.md),
> [M4 walkthrough](docs/modules/M4/walkthrough.md),
> [M4 test report](docs/modules/M4/test-report.md),
> [M4 evaluation evidence](eval/m4/evidence.md),
> [M5 design](docs/modules/M5/design.md),
> [M5 walkthrough](docs/modules/M5/walkthrough.md),
> [M5 test report](docs/modules/M5/test-report.md),
> [M5 T6 handoff](docs/modules/M5/t6-handoff.md),
> [M5 T6 review-fix handoff](docs/modules/M5/t6-review-fixes-handoff.md) and
> [M5 T6 R03 handoff](docs/modules/M5/t6-r03-handoff.md).

## Overview

The first chapter is **single-variable derivatives**. A student who keeps failing chain-rule exercises may actually be struggling with the power rule. The tutor tests that hypothesis by walking a prerequisite graph.

## Run the desktop app

Requirements: Windows 10/11 with WebView2, Node 24, stable Rust with `rustfmt` and
`clippy`, and Ollama 0.40 or newer with `qwen3.5:4b` pulled.

```powershell
npm ci
npm run tauri -- dev
```

Useful commands:

On a clean checkout, install dependencies and build the frontend **before** the Rust
gates: the Tauri build embeds `dist`, so `cargo test`/`clippy` need it to exist.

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

Environment and local services:

- `TUTOR_DB_PATH` overrides the SQLite file. A relative path resolves from the working
  directory. An empty value is a configuration error, not a request for the default path.
  Without it the database is created at
  `%LOCALAPPDATA%\ai-math-tutor\tutor.sqlite3`.
- The Ollama endpoint is fixed at `http://127.0.0.1:11434`. The app never starts,
  downloads or replaces a model and never sends data to a cloud service.
- Live diagnostic: start Ollama, `ollama pull qwen3.5:4b`, open the app, then select
  **Run diagnostic** in Overview. Measured tokens/second, time to first text and sampled
  RAM are recorded in [performance.md](docs/modules/M1/performance.md).
- Practice (M3): open **Practice** from the sidebar, enter an answer or guided
  decomposition fields, use **Preview**, **Confirm formulas**, **Check answer** and
  **Next exercise**. Practice works with Ollama stopped; attempts are saved to the local
  SQLite file. Vietnamese is the default UI language: Practice concept, title and prompt
  are localized and math renders through KaTeX/MathML, while grading and saved attempts
  stay canonical English; switching language keeps the current exercise and draft.
  Dark mode uses the Riptide palette and Light mode keeps an accessible sea-mist Riptide
  variant; see [M3 walkthrough](docs/modules/M3/walkthrough.md).
- Tutor (M5): open **Tutor** from the sidebar; preview and confirm formulas, check
  answers, use both prepared hints, work through diagnosis/Inconclusive/Gap Reteach and
  continue to the next item. The whole loop works with Ollama stopped. The optional
  "Use local Ollama to phrase hints" checkbox is off by default and uses the selected
  installed model only when enabled, with bounded timeout/retry, validation and prepared
  fallback. Vietnamese is the default UI language and English is switchable; Tutor
  exercise title/prompt, prepared hints and Reteach worked-example copy are localized
  from the core catalog, and a draft stays on the same session/item across language
  switches (a new item starts empty). Pending Tutor submit/restart/continue requests
  cannot overwrite a newer language selection; the latest language wins and a retry
  draft is preserved. See [M5 walkthrough](docs/modules/M5/walkthrough.md),
  [T6 QA report](docs/modules/M5/test-report.md),
  [T6 review-fix handoff](docs/modules/M5/t6-review-fixes-handoff.md) and
  [T6 R03 handoff](docs/modules/M5/t6-r03-handoff.md).
- M4 evaluation (offline, no Ollama): run
  `cargo run --locked -p tutor-core --example m4_eval` to regenerate
  `eval/m4/evidence.{json,md}`, or add `-- --check` to verify committed evidence. See
  [M4 walkthrough](docs/modules/M4/walkthrough.md) and
  [M4 test report](docs/modules/M4/test-report.md).
- Memory sampling helper: `scripts\measure-m1-ram.ps1` while a diagnostic is running.

Stable error codes returned at the Tauri boundary include `INVALID_CONFIG`, `INVALID_INPUT`,
`DB_OPEN_FAILED`, `DB_CORRUPT`, `DB_BUSY`, `DB_SCHEMA_UNSUPPORTED`, `OLLAMA_UNAVAILABLE`,
`MODEL_MISSING`, `LLM_TIMEOUT`, `LLM_PROTOCOL_ERROR`, `LLM_REQUEST_FAILED`,
`EXERCISE_NOT_FOUND`, `INVALID_PRACTICE_REQUEST`, `INVALID_PRACTICE_EXPRESSION` (with an
optional offending `field`), `CONTENT_CATALOG_INVALID`, `INVALID_TUTOR_REQUEST`,
`TUTOR_ITEM_NOT_FOUND`, `INVALID_TUTOR_EXPRESSION` (with optional `field`),
`TUTOR_CONTENT_INVALID`, `TUTOR_CONTENT_MISSING`, `TUTOR_MASTERY_INVALID`,
`TUTOR_NO_ELIGIBLE_CONCEPT`, `TUTOR_SESSION_NOT_FOUND`, `TUTOR_SESSION_INACTIVE`,
`TUTOR_CONTENT_VERSION_MISMATCH`, `TUTOR_STALE_REVISION`, `TUTOR_INVALID_PHASE`,
`TUTOR_SESSION_CORRUPT`, `TUTOR_SESSION_SERIALIZATION_FAILED` and
`MASTERY_UPDATE_FAILED`. The interface maps them to safe guidance in the selected UI
language; raw upstream bodies and stack traces are never displayed.

## Target design (later modules)

M3 implements verified grading and guided practice; M4 implements the concept graph,
BKT mastery, E1-E4 classification and bounded diagnosis; M5 implements the Tutor state
machine, prepared hints, diagnosis/reteaching, optional bounded local phrasing and the
chat-first bilingual Riptide shell. Remaining planned capabilities:

- **Study material search:** hybrid RAG with citations to the source (M6)
- **Photo input:** reads printed expressions, confirmed by the student before grading (M7)
- **MCP server:** exposes tutor tools to MCP clients (M8)
- **Local models:** inference runs through Ollama on your machine (M5 optional phrasing is local-only and default off)

## Tech stack

| Layer | Technology |
|---|---|
| Desktop app | Tauri 2, React, TypeScript, Vite, KaTeX |
| Core logic | Rust |
| LLM and vision | Ollama with `qwen3.5:4b` |
| Embeddings | `bge-m3` |
| Storage | SQLite with FTS5 |
| Math | `exmex` |
| MCP server | FastMCP (Python) |

## Architecture

```mermaid
flowchart TB
    UI["React UI"] --> CMD["Tauri commands"]
    CLIENT["MCP client"] --> MCP["FastMCP server"] --> CLI["tutor-cli"]

    subgraph Core["tutor-core (Rust)"]
        SESSION["Tutor session"]
        MATH["Math checker"]
        MODEL["Student model and diagnosis"]
        RAG["Retrieval"]
    end

    CMD --> SESSION
    CMD --> RAG
    SESSION --> MATH
    SESSION --> MODEL
    SESSION --> RAG
    CLI --> MATH
    CLI --> MODEL
    CLI --> RAG
    SESSION --> OLLAMA["Ollama"]
    RAG --> OLLAMA
    MODEL --> DB[("SQLite")]
    RAG --> DB
```

## How it works

### Tutoring loop

```mermaid
flowchart TD
    A["Present exercise"] --> B["Check answer"]
    B -->|Unverified| C["Ask the student to rewrite"]
    C --> B
    B -->|Verified| D["Update mastery"]
    D --> A
    B -->|Incorrect| E{"Third miss?"}
    E -->|No| F["Give a hint"]
    F --> B
    E -->|Yes| G["Probe prerequisites"]
    G --> H["Reteach with study material"]
    H --> A
```

If the probes do not give enough evidence, the tutor says the diagnosis is inconclusive and reviews the current concept.

### Retrieval

```mermaid
flowchart LR
    DOC["PDF, Markdown, TXT"] --> CHUNK["Chunk and embed"] --> DB[("SQLite")]
    Q["Question or knowledge gap"] --> KW["Keyword search"]
    Q --> VEC["Vector search"]
    DB --> KW
    DB --> VEC
    KW --> RRF["Reciprocal Rank Fusion"]
    VEC --> RRF
    RRF --> ANS["Answer with citations"]
```

## Design decisions

- **The LLM never overrides a verdict.** It writes hints and explanations.
- **Verification is numerical.** Answers are compared with the derivative at many sample points. This catches wrong answers but is not a formal proof.
- **Uncertainty is explicit.** An answer that cannot be checked does not change mastery.
- **Citations come from document metadata**, not from generated text.
- **Document content is treated as data**, never as instructions.

## Limitations

- Covers single-variable derivatives only
- Handwriting and scanned PDFs are not supported
- BKT parameters are not calibrated on real learner data

## Project structure

```
ai-tutor/
├── content/            # validated derivative practice catalog (M3/M4)
├── crates/tutor-core/  # storage, config, Ollama adapter, math checker, practice, M4 learner model
├── crates/tutor-core/examples/m4_eval.rs  # deterministic M4 scenario evaluation harness entry point
├── eval/m4/            # 20 hand-labeled scenarios, harness and emitted evidence
├── src-tauri/          # Tauri shell, managed state and thin commands
├── src/                # React interface, themes and KaTeX presentation
├── docs/               # specification and module evidence
├── scripts/            # local RAM sampling helper
└── .github/workflows/  # Windows CI
```

Planned later-module directories such as `tutor-cli/` and `mcp/` are not present yet.
