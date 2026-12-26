# M5 T4 handoff: prepared hints and optional bounded Ollama phrasing

Date: 2026-12-26.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m5-tutor`.
Base: `ba1bda667dc9398a99dd7e65d4353233d0dfee49` (`docs(session): approve m5 diagnosis and assign hint delivery`).
Prepared-hints commit: `39361e4f41fd64995582894d22f6c216433e8cfd`.
Optional-phrasing commit: `de93eff145cffb3e5ae7986782f7a27a484a471a`.
Status: T4 complete and ready for Codex review before T5; T5 not started; M5 remains `BUILD` and is not `DONE` or merged.

## Scope completed

T4 adds prepared hint delivery and optional bounded Ollama phrasing without adding a schema change or changing authored content.

### Prepared hints (`39361e4`)

- `TutorSessionSnapshot` now includes `hint: Option<TutorHint>` where `TutorHint` has:
  - `level` (1 or 2),
  - `kind` (`guidingQuestion` or `ruleReminder`),
  - `text`,
  - `source` (`prepared` or `ollama`).
- The session builder derives only the currently shown prepared hint from persisted
  `hint_level` and the current item's authored `TutorHints`:
  - level 0 -> `hint: null`,
  - level 1 -> authored guiding question, source `prepared`,
  - level 2 -> authored rule reminder, source `prepared`.
- Future hints, worked examples, targets, hypotheses and probe records are never
  serialized in normal snapshots. Reteach keeps its authored worked example and has
  `hint: null`; Diagnosis/Complete have `hint: null`.
- Hint level and phase persist through SQLite/reopen; resume reconstructs the
  prepared hint for the persisted level.

### Optional bounded Ollama phrasing (`de93eff`)

New public `crates/tutor-core/src/hints.rs` module and exports:

- `HintDeliveryOptions { enabled, model }`: default is disabled with `DEFAULT_MODEL`.
- `phrase_tutor_hint(database, catalog, snapshot, options, client) -> TutorSessionSnapshot`:
  - Returns the snapshot unchanged with zero LLM calls when disabled, no client is
    supplied, options model is blank/oversized, snapshot has no current hint
    (including Reteach/Complete/Diagnosis), or session context is already stale.
  - For enabled current hints, verifies session context via one short DB read, builds
    a bounded prompt containing only the current prepared hint/kind and strict JSON
    instructions (no hidden target, worked answer or future hint), releases all DB
    state, and awaits exactly one `LlmClient::generate` call.
  - Existing `OllamaClient::generate` retains its approved timeout and one-retry
    ceiling (one initial attempt plus at most one retry). T4 adds no second retry
    loop.
  - Accepts only strict bounded JSON with a single string field `text`:
    `#[serde(deny_unknown_fields)]`, raw response <= 2048 bytes, trimmed non-empty
    text <= 512 characters, no control characters, backticks, backslashes or `$`.
  - Rejects newly introduced math formulas not present in the authored hint and
    rejects answer-revealing text detected by extracting candidate expressions and
    checking them against the item's expression target or derivative via M2. Any
    rejection falls back to the prepared snapshot.
  - After the await, re-reads the session and accepts the phrasing only if session
    ID, revision, content version, phase, concept, item and hint level are unchanged;
    stale replies are ignored and the prepared snapshot is returned.
  - Accepted text returns a snapshot copy with `hint.source = "ollama"` and trimmed
    text. No database state is mutated by phrasing; persisted hint level/phase remain
    unchanged and resume reconstructs the prepared authored hint.
- `submit_tutor_answer_with_hints(...)`: synchronously commits the answer/session
  transition via `submit_tutor_answer`, then optionally applies
  `phrase_tutor_hint` outside the transaction. LLM/validation/stale failures leave
  the committed submission with its prepared hint.
- Authoring boundary: T4 never rewrites Reteach worked steps/formulas or item
  content; Reteach makes zero hint LLM calls and keeps authored material unchanged.

## Verification evidence

New `tests/tutor_hints.rs` (10 deterministic tests) plus
`hints::tests::detects_revealing_answers_and_new_formulas` (1 unit test):

- `disabled_and_missing_client_use_prepared_hints_with_zero_calls`: disabled/missing/blank
  model options make zero calls and show authored guiding then rule reminder; only
  current hint serialized; reopen restores persisted level/phase and prepared hint.
- `enabled_phrasing_accepts_strict_json_and_keeps_authored_formulas`: accepted strict
  JSON preserves authored `(a + b)^2` tokens; request prompt contains prepared hint
  and excludes target, worked answer and future rule; accepted hint source `ollama`;
  content/worked example unchanged; resume rebuilds prepared hint.
- `invalid_responses_fall_back_to_prepared_with_one_call_each`: malformed JSON, extra
  field, missing/non-string text, empty text, control character, backticks, oversized
  JSON/text, new formula and LaTeX response all fall back with exactly one generate
  call each.
- `answer_revealing_hints_fall_back_for_scalar_and_derivative_items`: scalar answer
  (`4`) and derivative answer (`2x`) leaks fall back; unit test also checks expression
  target and safe prose.
- `llm_failures_fall_back_and_only_one_generate_call_is_made`: Timeout, Unavailable,
  Protocol, ModelMissing, RequestFailed and InvalidInput each fall back after one fake
  call; `submit_tutor_answer_with_hints` timeout still commits exactly one attempt,
  mastery event and prepared hint.
- `mock_ollama_phrase_uses_at_most_one_retry_and_falls_back` and
  `mock_ollama_phrase_accepts_success_after_one_retry`: deterministic loopback mock
  server confirms at most two HTTP attempts (initial + one retry) overall, both
  failure fallback and success after transient 500.
- `stale_response_is_ignored_and_await_holds_no_database_lock`: fake client commits a
  second incorrect submission inside `generate` while awaiting; this succeeds without
  a DB lock deadlock, phrase rejects the stale reply, and prior-context stale call
  makes zero LLM calls.
- `reteach_has_no_hint_call_and_worked_example_stays_authored`: Reteach returns no
  hint, makes zero calls and preserves authored worked example.
- `prepared_hint_metadata_serializes_only_current_hint`: start hint null and first
  prepared hint metadata.

Final workspace gates on the pushed tree:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 180 passed; 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Logs: `D:\DevTools\Logs\M5-t4-rust-gates.txt`,
`D:\DevTools\Logs\M5-t4-frontend-gates.txt`,
`D:\DevTools\Logs\M5-t4-boundary-audit.txt`.
Rust breakdown (180 total, 0 failed): desktop unit 8; `tutor-core` unit 38
(including hint safety unit test and v1/v2 migrations); diagnosis 8; error
classification 8; llm mock 21; m4 evaluation 5; math checker 7; math decomposition
9; math normalization 8; math review regressions 2; practice catalog 9; practice
core 5; practice mastery 6; tutor content 13; tutor hints 10; tutor selection 5;
tutor session 18.

Static boundary audit: production `hints.rs`, `session.rs`, `attempt.rs`, `db.rs`
and `diagnose.rs` have zero runtime `.unwrap(`/`.expect(`, no Tauri, direct network,
Ollama HTTP or async-runtime dependencies (hints uses only the existing `LlmClient`
trait abstraction); `Cargo.toml`/`Cargo.lock` unchanged; no dependency was added.

## Changed files

- `crates/tutor-core/src/session.rs` (prepared `TutorHint` types, snapshot field and
  content-derived current hint).
- `crates/tutor-core/src/hints.rs` (new optional bounded phrasing, strict response
  validation, answer/formula safety, stale protection and fallback).
- `crates/tutor-core/src/lib.rs` (hints module and exports).
- `crates/tutor-core/tests/tutor_hints.rs` (new 10 tests), plus
  `crates/tutor-core/tests/tutor_session.rs` (snapshot literal hint field).
- `docs/modules/M5/t4-handoff.md`, `docs/STATUS.md`.

## Limitations and next action

- T4 only: T5 `preview_tutor_answer`/Tauri commands/Tutor UI and T6 native Windows
  walkthrough/final QA/walkthrough remain `NOT RUN` and not claimed.
- Accepted optional phrasing is returned in the snapshot for that delivery but is not
  persisted in SQLite; persisted hint level/phase resume reconstructs the authored
  prepared hint. T5 may call `phrase_tutor_hint` for optional phrasing on resumption.
- Optional phrasing safety is intentionally conservative/heuristic: it rejects new
  formula tokens and answer-revealing candidate expressions via M2; ambiguous prose
  falls back to authored content. Numerical checks are not symbolic proof.
- No live Ollama was used in tests; fake clients and loopback mock server are
  deterministic. Existing adapter timeout/retry behavior is unchanged.
- Untracked Owner files `1.ipynb` and `run.md` were preserved untouched.
- Independent review belongs to Codex; final sign-off/merge remains with Owner/Tech
  Lead. Next action: Codex review of T4 (`39361e4`, `de93eff`) before T5. Developer
  pauses here.
