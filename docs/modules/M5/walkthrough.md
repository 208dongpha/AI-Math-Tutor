# M5: Tutor

## What this module does (3-5 sentences, no unexplained jargon)

M5 adds a deterministic, single-skill **Tutor** view on top of the M2 math checker and M4 learner model. A learner works through one skill at a time: they preview and confirm the interpreted formulas, check an answer, receive prepared hints after mistakes, and enter a short diagnosis with rotating probes and a parallel worked example when repeated mistakes suggest a gap. The complete loop works offline with Ollama stopped; an optional, default-off local Ollama setting can rephrase prepared hints but never controls correctness, mastery, diagnosis or grading. The interface is bilingual Vietnamese/English with a chat-first Riptide shell, while all business rules and private authored content stay in Rust (`tutor-core`).

## How it works (Mermaid diagram)

```mermaid
flowchart TD
    UI["React UI: Chat / Tutor / Practice"] -->|"language, actions"| CMD["Thin Tauri commands"]
    CMD --> CORE["tutor-core (Rust)"]
    CORE --> CAT["content/tutor.json (EN + VI display copy)"]
    CORE --> GRADE["M2 math checker + M4 error classifier"]
    CORE --> DB[("SQLite: attempts, mastery, mastery_events, sessions")]
    CMD --> PROJ["Visible-snapshot localization projection"]
    PROJ --> UI
    UI -->|"optional opt-in only"| OLLAMA["Local Ollama 127.0.0.1:11434"]
    OLLAMA -. "validated phrasing or safe fallback" .-> CORE
```

The presentation projection only localizes the safe current item title/prompt/concept, an already-revealed prepared hint, or an already-authorized Reteach worked example. Grading targets, future hints, worked examples before authorization, hypotheses and probe records never enter public UI payloads.

## Main files (what each file does)

- `content/tutor.json`: reviewed core-only catalog — 24 items covering 12 derivative skills, English canonical fields, grading definitions and Vietnamese display copy (`vi` plus `conceptNames.vi`).
- `crates/tutor-core/src/tutor.rs`: catalog schema/validation, bilingual content metadata, deterministic item selection, grading and safe summary helpers.
- `crates/tutor-core/src/session.rs`: state machine and SQLite persistence (Present, Diagnosis, Reteach, Complete), stale-revision rejection, atomic attempt/mastery/event writes, and `localize_tutor_snapshot` visible-only display projection.
- `crates/tutor-core/src/hints.rs`: prepared hints and optional bounded Ollama phrasing validation/fallback.
- `src-tauri/src/commands.rs`: thin Tauri commands (`start_or_resume_tutor`, `preview_tutor_answer`, `submit_tutor_answer`, `continue_tutor`, `restart_tutor_session`), language parsing and error mapping.
- `src/api.ts`, `src/types.ts`, `src/components/TutorView.tsx`: Tauri bridge, safe types and accessible Tutor UI with preview/confirm gating, focus/error handling and language-driven reload.
- `src/i18n.tsx`, `src/authoredMath.ts`, `src/components/MathText.tsx`: vi/en UI dictionary, ASCII-math-to-KaTeX formatting with Unicode word-boundary protection and KaTeX/MathML rendering.
- `src/App.tsx`, `src/styles.css`: chat-first shell, sidebar collapse, Riptide palette/gradients and responsive/reduced-motion rules.
- `docs/modules/M5/t6-handoff.md`, `docs/modules/M5/test-report.md`, `docs/modules/M5/evidence/`: T6 handoff, QA report and native screenshots/database evidence.

## Technical decisions (what was chosen, why, and what else was considered)

- **Deterministic core owns learning decisions.** Tauri/React only translate actions and render safe snapshots. Grading, BKT mastery, diagnosis, probe rotation, Reteach selection and persistence are pure Rust/SQLite logic tested without a live model. This keeps Ollama unavailable/disabled from changing correctness or progress.
- **Prepared hints are always available; Ollama phrasing is opt-in.** Default-off prepared hints guarantee an offline path. When enabled, one bounded local request with timeout/retry and strict validation runs outside any DB transaction; unsafe, malformed or stale output falls back to authored text. Live local Ollama testing in T6 exercised this fallback safely.
- **Safe payload boundary.** Item summaries expose only ID, concept, title, prompt and answer fields; current hints appear only after they are earned, and worked examples only in authorized Reteach snapshots. Attempts persist `attempts.exercise` as canonical English JSON; localized strings are a separate display projection so existing DB rows/shape and English behavior remain stable.
- **Catalog content version retained at 1.** The catalog version is the schema/session compatibility marker for grading and state semantics. Vietnamese copy was added as additive display metadata with validation; existing content-version-1 sessions remain compatible without migration or forced restart. The existing content-version mismatch/restart path remains tested and would be used if item/grading/session semantics change.
- **Locale is frontend state, projected at the Tauri edge.** The existing `Language` preference (`vi` default, `en` selectable) is passed to Tauri tutor commands; core grading/DB/LLM signatures are unchanged. Localization is not bundled into frontend production code, preserving the core-only catalog boundary.
- **KaTeX rendering for authored prose and formulas.** `formatAuthoredMath` converts ASCII math to KaTeX-safe delimiters while preserving Vietnamese prose; a Unicode word-boundary guard prevents words such as `một` or `hàm` from being split into accidental variables. KaTeX runs with `trust: false` and HTML+MathML output.
- **Riptide and chat-first shell.** The Owner replaced Dusk with Riptide navy/ocean-blue/cyan/teal tokens and static performance-friendly gradients; reduced-motion rules disable transitions/animations. The shell defaults to a local-only Chat view clearly stating document retrieval/citations are M6 work, preserving Tutor/Practice navigation.

## How to run and verify (exact commands and expected results)

Set the D-drive toolchain environment from [M1 environment](../M1/environment.md) in each shell, then run from the repository root:

```powershell
npm ci
npm run build
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
npm run lint
npm run typecheck
npm test -- --run
```

Expected on the tested tree (`988f4f0`): every command exits 0; Rust workspace reports 206 passed/0 failed; frontend reports 108 passed in 10 files; Vite build succeeds with only the existing chunk-size advisory.

Run the desktop app locally without touching the Owner database:

```powershell
$env:TUTOR_DB_PATH = 'D:\DevTools\Temp\my-qa\tutor.sqlite3'
npm run tauri -- dev
```

Manual verification checklist:

1. Launch with Ollama stopped; confirm the default Vietnamese Chat/Riptide screen and switch language with the sidebar selector.
2. Open Tutor; confirm the current item title/prompt/concept and controls appear in Vietnamese, then switch to English and confirm they reload in English without changing the DB IDs/session revision.
3. Submit an incorrect answer (e.g. `x^2 + 2*x + 4` for `algebra-expand-square`): confirm preview/confirm gating, prepared guiding hint in the selected language and draft retention.
4. Submit two more incorrect answers: confirm the rule reminder and Inconclusive/Gap Reteach worked example appear only when authorized, with KaTeX/MathML and translated labels.
5. Close and relaunch the app: confirm the committed session resumes at the same phase/revision. For a scalar item such as `composition-evaluate-at-point`, enter `x` to see a real `Unverified` field error with draft retained and no mastery event; rewrite to `19` for `Verified`.
6. Inspect SQLite with `PRAGMA integrity_check`, `sessions`, `attempts`, `mastery`, `mastery_events`; verify `attempts.exercise` remains canonical English JSON and session `content_version` is 1.

Native T6 evidence and commands are recorded in [test-report.md](test-report.md) and [t6-handoff.md](t6-handoff.md).

## Limits and remaining issues

- Windows 11/WebView2 only was tested natively; other platforms are not verified.
- Optional local Ollama phrasing live run returned HTTP 200 but strict validation rejected its output and fell back to authored hints; accepted live phrasing (`source=ollama`) was not observed. Deterministic fake-client tests cover the accepted, retry and fallback paths.
- The optional phrasing validator is ASCII/English-oriented; Vietnamese live accepted phrasing was not tested and safely uses prepared localized hints in deterministic tests.
- Numerical `Verified` is seeded-sample numerical agreement, not symbolic proof. BKT parameters/thresholds are uncalibrated; mastery estimates make no claim of learning improvement.
- Vietnamese localization covers Tutor learner-facing authored item/concept/hint/Reteach copy; other authored Practice catalog copy remains English.
- Riptide matches the written palette/gradient addendum rather than a pixel-specified reference image; T6 screenshots are saved under [evidence/](evidence/), and M5 is not `DONE` until Codex independent review and Owner/Tech Lead sign-off.

## Possible interview questions (3-5 questions with suggested answers)

1. **How does the tutor work without the LLM?** Prepared catalog content, grading, BKT mastery, error hypotheses, diagnosis and Reteach are deterministic Rust logic stored in SQLite. The LLM is optional and only rephrases the current prepared hint, with validation and fallback; it never decides correctness or progression.
2. **How do you stop hints or worked examples from leaking in the UI payload?** Public item summaries contain only safe display fields; hints appear only in `snapshot.hint` when revealed, and worked examples only in an authorized Reteach payload. Snapshot serialization and native payload audits assert hidden targets, grading, future hints and unauthorized worked examples are absent.
3. **Why keep `attempts.exercise` in English when the UI is Vietnamese?** Persisted attempt JSON is part of the database contract and canonical content identity; localization is a visible-only projection. Keeping it canonical avoids rewriting history, keeps tests/English behavior stable and lets the UI switch languages without changing recorded attempts.
4. **Why did the catalog version stay at 1 after adding Vietnamese copy?** Version 1 marks grading/selection/session schema compatibility, which did not change; localized strings are additive validated display metadata. Existing sessions remain compatible, and the existing mismatch/restart mechanism remains tested for future semantic changes.
5. **What was the hardest correctness risk in localization?** Preventing Vietnamese words that begin with ASCII letters plus diacritics (for example `một`, `hàm`) from being tokenized as single-letter KaTeX variables, while still rendering formulas such as `(x + 2)^2` with KaTeX/MathML. The Unicode word-boundary guard and catalog-wide formatting tests cover this.
