# M5 T4 handoff: prepared hints and optional bounded Ollama phrasing

Date: 2026-12-26.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m5-tutor`.
Base: `ba1bda667dc9398a99dd7e65d4353233d0dfee49` (`docs(session): approve m5 diagnosis and assign hint delivery`).
Prepared-hints commit: `39361e4f41fd64995582894d22f6c216433e8cfd`.
Optional-phrasing commit: `de93eff145cffb3e5ae7986782f7a27a484a471a`.
Review-fix commits: `a82b631c2cf44c00533d4a4d6731073972075520` (authored hint copy), `c732125007ce39d88bdd6d3061cdf974525b29bc` (bounded phrasing validator), `3bb2728b8a9bb00b909f4884de25e52cb7ca9426` (prime fidelity and meaning-anchor preservation), `a64b2f734c9d29627f84a67a7d7f739ea49aaa41` (complete token/numeric coverage).
Status: T4 review findings R01–R04 addressed at `a64b2f7` and ready for Codex re-review before T5; T5 not started; M5 remains `BUILD` and is not `DONE` or merged.

## Scope completed

T4 adds prepared hint delivery and optional bounded Ollama phrasing without adding a schema change. The R01/R02 follow-up updates authored hint copy in `content/tutor.json`; authored worked examples stay unchanged for Reteach.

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
    text <= 512 characters, ASCII-only, no control characters, backticks,
    backslashes or `$`.
  - Requires the exact ordered authored formula spans to remain unchanged, allows
    only authored words plus bounded paraphrase/function/synonym vocabulary,
    requires at least 75% of authored content words to remain covered, and keeps
    question hints as questions. Rejects word-bag answer reconstruction.
  - Rejects answer-revealing text detected by extracting candidate expressions and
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

## R01/R02 review-fix evidence

Red baseline before the fix (`D:\DevTools\Logs\M5-t4-r01-r02-red-e98b27d.txt`,
`tutor_hints` 10 passed / 5 failed): fake prose `"The answer is four."` was accepted
on `limit-removable-hole`; Unicode `"Try 2×x."` was accepted on `direct-square`;
reordered formula `b^2 + 2ab + a^2` was accepted; the 24-item audit reported
trig/exp/log prepared-hint answer disclosures; and disabled/fallback/resume delivery
regressed on those items.

R01 fixes (`c732125`):

- Rejects non-ASCII and control/backtick/backslash/`$` output, requires exact ordered
  formula spans, bounds vocabulary/grammar as described above, and guards question
  shape. M2 answer-revealing checks still run after bounded validation; isolated
  numeric subexpressions inside a longer authored formula do not count as standalone
  disclosures.
- Added delivery regressions for prose scalar disclosure, Unicode derivative
  disclosure, changed formula operator order, removed authored formula, unrecognized
  prose, word-bag self-derivative reconstruction, and valid formula-preserving
  paraphrases. Zero-call disabled/missing-client and one-call/retry-ceiling tests
  remain in place and pass.

R02 fixes (`a82b631`):

- Updated both hint levels for `trig-sine-derivative`,
  `trig-cosine-derivative`, `exp-natural-derivative` and
  `log-natural-derivative` so hints cue the rule/sign/domain method without naming or
  stating the final answer. Also removed derivative-component disclosures from
  `sum-cubic-constant`, `product-x-exp` and `quotient-x-squared-over-exp` hints;
  worked examples are unchanged in `content/tutor.json` for Reteach.
- `prepared_hints_audit_blocks_direct_answers_for_all_items` checks both levels of
  all 24 items for empty/identical hints and answer cues;
  `authored_prepared_hints_pass_strict_validation_for_all_items` validates all 24
  items at both levels through the strict validator; and
  `disabled_fallback_and_resume_delivery_stays_safe_for_trig_and_exp_items` covers
  both trig and exp/log two-item skills with Ollama disabled (zero calls), both
  prepared levels, unsafe phrasing fallback, reopen/resume equality and second-item
  delivery.

Final workspace gates after R01/R02 fixes:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 187 passed; 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Logs: `D:\DevTools\Logs\M5-t4-r01-r02-rust-gates.txt`,
`D:\DevTools\Logs\M5-t4-r01-r02-frontend-gates.txt`,
`D:\DevTools\Logs\M5-t4-r01-r02-boundary-audit.txt`; earlier T4 logs remain at
`M5-t4-rust-gates.txt`, `M5-t4-frontend-gates.txt`,
`M5-t4-boundary-audit.txt`.
Rust breakdown (187 total, 0 failed): desktop unit 8; `tutor-core` unit 39
(including hint safety and 24-item prepared-hint validation tests and v1/v2
migrations); diagnosis 8; error classification 8; llm mock 21; m4 evaluation 5; math
checker 7; math decomposition 9; math normalization 8; math review regressions 2;
practice catalog 9; practice core 5; practice mastery 6; tutor content 13; tutor
hints 16; tutor selection 5; tutor session 18.

Static boundary audit: production `hints.rs`, `session.rs`, `attempt.rs`, `db.rs`
and `diagnose.rs` have zero runtime `.unwrap(`/`.expect(`, no Tauri, direct network,
Ollama HTTP or async-runtime dependencies (hints uses only the existing `LlmClient`
trait abstraction); `Cargo.toml`/`Cargo.lock` unchanged; no dependency was added.

## R01 prime fidelity and R03 meaning preservation (re-review at 8ae4372)

Red baseline before the fix (`D:\DevTools\Logs\M5-t4-r01r03-red-ab18456.txt`,
`tutor_hints` 16 passed / 2 failed):

- `rejects_lost_derivative_primes_in_product_rule_delivery` reproduced that fake
  delivery accepted all three prime-loss variants of
  `product-x-sin-x` level two: both outer/final marks lost, outer `(u*v)'` mark
  lost alone, and final `v'` mark lost alone (middle `u'` loss was already rejected).
- `rejects_negated_limit_instruction_but_accepts_meaning_preserving_paraphrase`
  reproduced that `"Do not divide numerator ..."` was accepted for
  `limit-infinity-rational` level two instead of falling back to `Prepared`.

R01 fixes (`3bb2728`):

- `trim_prose_punctuation` no longer strips apostrophes, and
  `is_expression_token`/`has_math_marker` accept derivative primes as math tokens.
  Ordered formula spans now retain `'` marks, so any loss or modification of
  `(u*v)'`, `u'`, `v'`, quotient primes or chain-rule primes changes the span and
  forces prepared fallback.
- The delivery regression uses `submit_tutor_answer_with_hints` with one fake call
  per case and requires exact prepared level-two fallback for losing the outer mark,
  the final mark, both, and the middle mark separately. The 24-item strict
  self-validation covers all authored prime-bearing quotient and chain hints too.

R03 fixes (`3bb2728`):

- Replaced the bag-of-words/content-coverage check with a bounded ordered
  **meaning-anchor skeleton**: only listed neutral scaffolding words may be inserted
  or removed; every other authored prose word must appear in the same order, with
  substitutions allowed only through reviewed polarity/direction-preserving
  synonym groups. Candidate vocabulary accepts only authored words, neutral
  scaffolding or reviewed synonyms. The unsafe drop/keep opposite mapping was
  removed, `tend`/`approach` were merged, and `use`/`apply` were added.
- Added `"Do not "` (and any added negation, modal, quantity or other
  non-neutral word) is rejected; removing a prepared `not` is also rejected.
- `rejects_negated_limit_instruction_but_accepts_meaning_preserving_paraphrase`
  uses end-to-end `submit_tutor_answer_with_hints` delivery: the negated prefix
  makes one fake call and returns the exact prepared reminder; positive
  `"Divide numerator and denominator by the highest power of x; lower-order terms
  approach zero as x tends to infinity."` makes one call and is accepted with
  source `ollama`. Positive algebra cases were updated to safe bounded variants
  (`without omitting` and `Use the pattern ... and then combine like terms`), the
  mock retry-success case uses the safe variant, and the unit test accepts the
  `Apply` synonym while rejecting negated and prime-altered output. Zero-call and
  retry-ceiling regressions still pass.

Final workspace gates after R01/R03 fixes:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 189 passed; 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Logs: `D:\DevTools\Logs\M5-t4-r01r03-rust-gates.txt`,
`D:\DevTools\Logs\M5-t4-r01r03-frontend-gates.txt`,
`D:\DevTools\Logs\M5-t4-r01r03-boundary-audit.txt`; earlier T4 logs remain at
`M5-t4-r01-r02-*` and `M5-t4-*`.
Rust breakdown (189 total, 0 failed): desktop unit 8; `tutor-core` unit 39;
diagnosis 8; error classification 8; llm mock 21; m4 evaluation 5; math checker 7;
math decomposition 9; math normalization 8; math review regressions 2; practice
catalog 9; practice core 5; practice mastery 6; tutor content 13; tutor hints 18;
tutor selection 5; tutor session 18.

Static boundary audit: production `hints.rs`, `session.rs`, `attempt.rs`, `db.rs`
and `diagnose.rs` have zero runtime `.unwrap(`/`.expect(`, no Tauri, direct network,
Ollama HTTP or async-runtime dependencies; `Cargo.toml`/`Cargo.lock` unchanged.

## R04 complete coverage and unexamined numeric text (re-review at 4637703)

Red baseline before the fix (`D:\DevTools\Logs\M5-t4-r04-red-8875eb5.txt`,
`tutor_hints` 18 passed / 1 failed):

- `rejects_bracketed_and_punctuation_attached_numeric_disclosures` reproduced the
  review finding and related variants: fake delivery accepted the exact prepared
  level-two reminders with appended ` [4]`, ` [4].`, ` word[4]`, ` [7]` on
  `limit-removable-hole` and ` [19]` on `composition-evaluate-at-point`, returning
  source `ollama` instead of prepared fallback.

R04 fix (`a64b2f7`):

- `analyze_hint` now computes `has_unaccounted_text`: every raw token outside a
  matched formula run must be fully accounted for as ASCII alphabetic prose (with
  hyphenated compounds allowed). Digits, brackets, underscores, other symbols or
  unexpected internal punctuation are rejected before formula/anchor/vocabulary
  checks.
- Combined with the existing exact formula-span comparison, any added numeric
  material either creates a new formula span (mismatch) or an unaccounted token
  (reject), including when attached to brackets, trailing punctuation or prose
  tokens. All 24 authored items at both hint levels still pass the strict
  self-validation audit, and positive paraphrases (enabled, mock-retry and
  meaning-preserving limit synonym paraphrases) remain accepted.
- The new regression uses end-to-end `submit_tutor_answer_with_hints` with one fake
  call per case and requires exact prepared level-two fallback for all bracketed,
  punctuation-attached and prose-attached numeric suffixes, including `[4]` and
  `[19]`.

Final workspace gates after R04 fixes:

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 190 passed; 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Logs: `D:\DevTools\Logs\M5-t4-r04-rust-gates.txt`,
`D:\DevTools\Logs\M5-t4-r04-frontend-gates.txt`,
`D:\DevTools\Logs\M5-t4-r04-boundary-audit.txt`; earlier T4 logs remain at
`M5-t4-r01r03-*`, `M5-t4-r01-r02-*` and `M5-t4-*`.
Rust breakdown (190 total, 0 failed): desktop unit 8; `tutor-core` unit 39;
diagnosis 8; error classification 8; llm mock 21; m4 evaluation 5; math checker 7;
math decomposition 9; math normalization 8; math review regressions 2; practice
catalog 9; practice core 5; practice mastery 6; tutor content 13; tutor hints 19;
tutor selection 5; tutor session 18.

Static boundary audit: production `hints.rs`, `session.rs`, `attempt.rs`, `db.rs`
and `diagnose.rs` have zero runtime `.unwrap(`/`.expect(`, no Tauri, direct network,
Ollama HTTP or async-runtime dependencies; `Cargo.toml`/`Cargo.lock` unchanged.

## Changed files

- `crates/tutor-core/src/session.rs` (prepared `TutorHint` types, snapshot field and
  content-derived current hint).
- `crates/tutor-core/src/hints.rs` (new optional bounded phrasing, strict response
  validation, immutable authored math including primes, complete token coverage,
  ordered meaning anchors, reviewed synonyms, answer safety, stale protection and
  fallback).
- `crates/tutor-core/src/lib.rs` (hints module and exports).
- `crates/tutor-core/tests/tutor_hints.rs` (19 tests), plus
  `crates/tutor-core/tests/tutor_session.rs` (snapshot literal hint field).
- `content/tutor.json` (reviewed non-revealing prepared hints; worked examples
  unchanged).
- `docs/modules/M5/t4-handoff.md`, `docs/STATUS.md`.

## Limitations and next action

- T4 only: T5 `preview_tutor_answer`/Tauri commands/Tutor UI and T6 native Windows
  walkthrough/final QA/walkthrough remain `NOT RUN` and not claimed.
- Accepted optional phrasing is returned in the snapshot for that delivery but is not
  persisted in SQLite; persisted hint level/phase resume reconstructs the authored
  prepared hint. T5 may call `phrase_tutor_hint` for optional phrasing on resumption.
- Optional phrasing safety is intentionally conservative/bounded: it requires
  complete token coverage, immutable authored formulas including primes, ordered
  meaning anchors, neutral scaffolding, reviewed synonyms and question shape, and
  checks answer-revealing candidate expressions via M2; unrecognized, numeric or
  meaning-altered text falls back to authored content. Numerical checks are not
  symbolic proof.
- No live Ollama was used in tests; fake clients and loopback mock server are
  deterministic. Existing adapter timeout/retry behavior is unchanged.
- Untracked Owner files `1.ipynb` and `run.md` were preserved untouched.
- Independent review belongs to Codex; final sign-off/merge remains with Owner/Tech
  Lead. Next action: Codex re-review of T4 R04 fix (`a64b2f7`) before T5.
  Developer pauses here.
