# M5: Tutor test plan

Status: active spec- and design-derived QA plan; execution evidence belongs in
`test-report.md` and per-task handoffs.
Author: QA, DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `main` (main-only workflow; T6 delivered on main).
Sources: [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md) sections 4-7, 11 and 13;
[AGENTS.md](../../../AGENTS.md); approved [design](design.md) at `844b088` and Owner
addenda; [design approval](design-approval.md); M1-M4 merged evidence.

This plan is written from the specification and approved design, not from the
implementation. M5 delivers the deterministic tutoring loop and prepared content on top
of M4. The complete module must work with Ollama disabled; optional LLM phrasing must
never control correctness, mastery, diagnosis or progression. T1-T6 are delivered on
main; execution evidence is in [test-report.md](test-report.md), [t6-handoff.md](t6-handoff.md)
and [walkthrough.md](walkthrough.md). Independent Codex review and Owner/Tech Lead
sign-off remain pending.

## 1. Test classification and commands

| Category | Scope | External dependency | Gate |
| --- | --- | --- | --- |
| Deterministic `tutor-core` unit/integration tests | T1 tutor content validation, coverage, targets/domains, hints/worked examples, deterministic selection, M2/M4 grading; later T2-T4 session/hints/diagnosis | None; temporary databases/fake LLM only | Mandatory |
| Tauri boundary tests | T5 commands, snapshot payload boundaries, no hidden targets/templates/future hints, Practice command regression | Temporary local SQLite file | Mandatory from T5 |
| Frontend Vitest tests | T5 Tutor UI, KaTeX preview/confirmation, field errors, keyboard/focus, responsive Riptide UI, chat-first bilingual shell and collapse, preserved Practice UI | jsdom/mocked invoke | Mandatory from T5 |
| Workspace quality gates | Rust fmt/clippy/tests, frontend lint/typecheck/build/tests | No live model | Mandatory before every push to `main` |
| Native Windows walkthrough | T6 complete session with Ollama stopped, restart, both hints, diagnosis, reteaching and next item, DB evidence | Windows 11 + WebView2; temporary QA DB; Ollama stopped | Mandatory for T6 |
| Static boundary review | Business logic in `tutor-core`; no Tauri/UI business rules; no runtime `unwrap()`/`expect()`; hidden content not in serialized snapshots | None | Mandatory each task |
| Documentation review | Task handoffs, test report PASS/FAIL/NOT RUN, seven-section English walkthrough, README/STATUS accuracy | None | Mandatory for T6 |

Commands to run for each completed feature and final QA:

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
npm run lint
npm run typecheck
npm run build
npm test
```

Set the D-drive toolchain environment from [M1 environment](../M1/environment.md) in
each shell. Focused commands do not replace the full gates.

## 2. Acceptance criteria and verification matrix

### M5-AC1 (T1) — reviewed content and deterministic selection/grading

- **Type:** Deterministic Rust catalog/validation/selection/grading tests.
- **Checks:**
  1. `content/tutor.json` (or equivalent validated tutor content) covers all **12**
     skills from the validated derivative concept graph with at least **two distinct**
     single-skill items per skill (at least 24 items); item IDs are stable, unique, and
     each item references one existing concept.
  2. The four existing Practice items and IDs (`direct-square`, `product-x-sin-x`,
     `quotient-sin-x-over-x`, `composition-sin-x-squared`) remain valid and are
     preserved as tutor items; Practice catalog and UI payload behavior are unchanged.
  3. Every item has a title/prompt, two non-empty prepared hints (guiding question and
     rule reminder; distinct) and a worked parallel example with title, prompt, at
     least two detailed steps and an answer.
  4. Derivative items validate variable/outerVariable grammar, allowed function subset,
     finite ordered interval, function normalization and input form; grading uses M2
     numerical grading for direct, product, quotient and composition forms.
  5. Expression-target items (prerequisites and implicit differentiation) declare an
     author-verified target expression, single-variable grammar/allowed functions, a
     finite ordered domain and seed; target normalizes and is sufficiently defined on
     the domain. Grading uses the M4 expression-equivalence checker on that domain.
  6. Limit items ask for the value of a specific limit as an authored constant target
     and are never graded by sampling the original function near a singularity.
     Implicit-differentiation items specify a point and ask for the slope there as a
     constant target. Every correct target/solution is hand-verified by tests (all 24
     correct answers return Verified; curated wrong answers return Incorrect).
  7. Invalid content is rejected with typed errors: malformed JSON, unsupported
     version, no items, invalid/duplicate item IDs, unknown concept, skill with fewer
     than two items (missing coverage), duplicate prompt within a concept, invalid
     grading/grammar/interval/domain/target, empty or duplicate hints, and empty or
     insufficient worked examples.
  8. Deterministic selection chooses the lowest-mastery concept below the inclusive
     `0.95` threshold whose direct prerequisites are all `>= 0.95`, using prior `0.3`
     for missing mastery and concept ID as tie break. Fresh profile (empty mastery)
     starts at `algebraic-manipulation`. All concepts `>= 0.95` returns completion
     (offer Practice). A concept lacking items returns typed missing-content selection
     handling (and valid catalogs already reject missing coverage).
  9. Items within a skill rotate deterministically in content order, avoiding the
     immediately previous item when that item belongs to the selected skill; repeated
     selection without an intervening item advances through at least two distinct
     items and never repeats back-to-back.
  10. Raw tutor targets, hidden grading data and future hints/worked examples are not
      serialized into any Practice exercise payload or public safe summary; Practice
      catalog's 4 exercises and existing Practice tests remain green.
  11. Production tutor code contains no `.unwrap()`/`.expect()` on runtime input and no
      Tauri/network/Ollama dependency.
  12. Scalar expression items (limits, point evaluations and slopes) are explicitly
      marked scalar in content and require variable-free numeric answers; variable-bearing
      expressions return Unverified with answer-field feedback before numerical
      equivalence; feedback must not include numeric examples that could disclose an
      answer. Arithmetic such as `-6/8`, formula exercises and M2 tolerances remain
      accepted, and formula items declare the variable used in their prompt (for example
      `h` for the difference-quotient simplification).

### M5-AC2 (T2, delivered) — session and persistence

- **Type:** Table-driven core tests with temporary SQLite databases.
- **Checks:**
  1. Additive versioned migration adds session state (current item, phase, hint level,
     item rotation, hypotheses, ordered probe records, active probe, revision, content
     version) while preserving M3/M4 tables/data and existing attempts/mastery.
  2. Start/resume returns a committed snapshot; every transition in the design table
     (Unverified rewrite, Correct with hint-aware M4 BKT, first/second Incorrect hints,
     third Incorrect diagnosis, probe progression, Gap/Inconclusive reteach, next item)
     is deterministic and table-tested.
  3. Attempt, mastery, event and session revision commit in one transaction; rollback
     leaves none; stale/duplicate submissions reject before writing; save failure keeps
     draft retry; resume after restart restores each phase; content-version mismatch
     requires explicit restart without deleting learning history.
  4. Serialized `TutorSubmission` uses a safe public verdict: Incorrect identifies
     status/stage without serializing counterexample expected values, while SQLite
     attempts keep full evidence and Practice behavior is unchanged. Unverified keeps
     field-specific actionable feedback; scalar limit/slope examples cover both.

### M5-AC3 (T3, delivered) — diagnosis and reteaching integration

- **Type:** Deterministic session/core tests.
- **Checks:**
  1. Third Incorrect starts M4 diagnosis from empty probe history with the answer's
     hypotheses; original attempt is outside the six-probe budget; no nested diagnosis.
  2. `NextProbe` presents one item for that skill with repeat rotation; each completed
     probe consumes one slot including Unverified; BKT applies only to scored outcomes
     at hint level zero; Unverified creates no mastery event.
  3. Trace Gap, NoHypotheses and BudgetExhausted, including Gap on the sixth probe and
     Unverified probes; exactly one mastery event per eligible submission; Reteach shows
     detailed parallel example and uncertainty for Inconclusive review; episode resets.
  4. Persist the terminal Gap/Inconclusive Reteach target and uncertainty atomically
     with the transition, reconstruct Reteach independently from later Practice mastery
     updates, roll back the decision on failed save, preserve v1/v2 history through the
     additive v3 migration, and use current mastery only for subsequent continue selection.

### M5-AC4 (T4, delivered) — prepared and optional LLM hint delivery

- **Type:** Deterministic tests with fake `LlmClient`; no live Ollama.
- **Checks:**
  1. Ollama disabled/stopped performs zero LLM calls and shows prepared guiding question
     then rule reminder from content.
  2. Optional phrasing uses existing timeout and at most one retry; malformed/oversized
     JSON, missing/empty text, answer-revealing hints and stale replies are rejected and
     fall back to prepared content; formulas/steps stay authored.
  3. No network wait occurs inside a DB transaction; hint level and phase persist.

### M5-AC5 (T5, delivered) — Tauri boundary and Tutor UI

- **Type:** Tauri command tests, React Testing Library/Vitest tests and native window
  checks.
- **Checks:**
  1. Thin commands `start_or_resume_tutor`, `preview_tutor_answer`,
     `submit_tutor_answer`, `continue_tutor` return safe snapshots/field-aware errors;
     Rust resolves item/phase/hint level; snapshots never include server targets,
     templates or future hints.
  2. Tutor view sits alongside Practice in the Riptide theme (both dark and light
     variants); exercises require KaTeX preview and confirmation after edits; field
     errors identify malformed fields; feedback is announced; focus/current step stays
     visible; narrow layout and keyboard operation pass. The chat-first shell, Vietnamese
     default/English switch and persistent desktop sidebar collapse preserve the mobile
     drawer, with local-only composer behavior and reduced-motion support.
  3. Practice remains fully functional with its existing payload/UI behavior and tests.

### M5-AC6 (T6, delivered) — native walkthrough, QA and English walkthrough

- **Type:** Native Windows WebView2 run with Ollama stopped plus final workspace gates.
- **Checks:**
  1. Complete native session: start/resume, preview/confirm, Unverified rewrite, wrong
     answers with both prepared hints, third-incorrect diagnosis, probes, Gap and
     Inconclusive/reteach paths, next item, app restart mid-session.
  2. Inspect SQLite evidence from the same run; record attempt/mastery/event/session
     counts, revision and content version; verify hidden targets/hints absent from UI
     payloads.
  3. Run full workspace gates, complete `test-report.md` per AC/failure path, write
     seven-section English `walkthrough.md`, update README/STATUS, and hand off.

## 3. Mandatory failure-path matrix

| ID | Failure scenario | Trigger | Expected |
| --- | --- | --- | --- |
| M5-FP-01 | Invalid/missing tutor content | Malformed JSON/version, duplicate/invalid ID, unknown concept, skill with <2 items, duplicate prompt | Typed `TutorContentError`; built-in catalog fails closed |
| M5-FP-02 | Bad hints/worked example | Empty/equal hints, empty title/prompt/steps/answer, fewer than two steps | Typed validation error; no item served |
| M5-FP-03 | Bad grading definition | Unsupported function, invalid variable/outerVariable/grammar, malformed function/target, non-finite/reversed/empty interval/domain, target undefined on domain | Typed validation error; no content served |
| M5-FP-04 | Wrong mathematical target/domain | Wrong derivative answer, wrong constant slope/limit target, out-of-domain denominator/log argument, malformed learner answer | Correct answer verified; wrong answer Incorrect/Unverified per M2/M4; never accept wrong target |
| M5-FP-05 | Limit sampled near singularity | Limit item grading path | Grading compares authored constant target with answer on declared safe domain; no original-function sampling near singularity |
| M5-FP-06 | Selection tie/fresh/all-mastered/missing | Empty mastery; equal mastery eligible concepts; all >=0.95; selected skill no items | Fresh selects algebraic-manipulation; tie by concept ID; Complete when all mastered; missing-content result/validation error as applicable |
| M5-FP-07 | Rotation repeats immediate item | Select same skill with last item ID | Next distinct item in content order, never same back-to-back |
| M5-FP-08 | Hidden target/hint/template leak | Any serialization/Tauri payload for Tutor/Practice | Hidden targets, grading internals, hints and worked examples absent; Practice payload unchanged |
| M5-FP-09 | Session transition/revision error (T2 delivered) | Unverified/correct/hint/wrong/diagnosis/reteach, stale/duplicate submit, rollback, restart, content mismatch | Deterministic transition, one atomic transaction, no partial rows, explicit restart only |
| M5-FP-10 | Diagnosis/reteach error (T3 delivered) | No hypotheses, budget exhausted, sixth-probe Gap, Unverified probes, nested diagnosis | Correct Gap/Inconclusive/reteach behavior; one event per eligible submission |
| M5-FP-11 | Hint/LLM failure (T4 delivered) | Disabled/timeout/malformed/answer-revealing/stale reply | Zero calls when disabled; safe fallback to authored hints; bounded retry |
| M5-FP-12 | Tauri/UI accessibility or Practice regression (T5 delivered) | Hidden payload, stale confirmation, field errors, keyboard/narrow, Ollama stopped | Safe payload, accessible deterministic UI, Practice tests unchanged |

## 4. Evidence required in `docs/modules/M5/test-report.md`

1. Tested commit SHAs, branch, UTC timestamp, QA agent, OS/tool versions.
2. Per acceptance criterion M5-AC1..AC6 and failure path M5-FP-01..M5-FP-12:
   `PASS`, `FAIL` or `NOT RUN`, exact commands/steps and actual output.
3. T1 content verification: 24 items/12 skills coverage, four preserved Practice IDs,
   hand-verified correct/wrong answers for every item, target/domain checks, validation
   error cases, selection tie/fresh/rotation/all-mastered/missing-content tests, and
   Practice regression evidence.
4. T2-T6 transaction, session, diagnosis, hint/fake-client and native walkthrough
   evidence as implemented.
5. Exact workspace gate commands, exit codes, Rust/frontend test counts and log paths.
6. Limitations: uncalibrated BKT, numerical verification not proof, no claim of learner
   improvement, current catalog only has Practice exercises for four skills, native
   testing Windows/WebView2 only, independent review/sign-off boundary.
7. Statement that QA report is not independent approval; Codex review and Owner/Tech
   Lead sign-off remain required and M5 is not `DONE`.

## 5. Definition of Done for M5 QA

- All M5 acceptance criteria and failure paths are `PASS` with actual evidence, or any
  `FAIL` is reported with `ID, severity, steps, expected, actual, commit`.
- All required workspace gates pass on the pushed `main` tree.
- `test-plan.md`, `test-report.md`, seven-section English `walkthrough.md`, task
  handoffs, README and STATUS are accurate.
- Independent Codex review and Owner/Tech Lead sign-off remain required; QA does not
  approve its own implementation, merge, or mark M5 `DONE`.

## 6. T6 review-fix acceptance checks (R01/R02, added 2027-01-01)

These checks are derived from [review-t6.md](review-t6.md) and the spec, not from the implementation.

### M5-AC7 (T6 review fixes R01/R02) — Practice localization and Tutor draft retention

- **Type:** Rust catalog/Tauri command tests, React Testing Library/Vitest tests and workspace gates; native Windows/WebView2 recheck required before sign-off.
- **R01 checks:**
  1. `list_practice_exercises` with `"en"` and `"vi"` returns all 4 exercises (not a subset) with localized concept, title and prompt when Vietnamese is selected; unsupported language returns `INVALID_INPUT`.
  2. Practice title and prompt render authored math as KaTeX/MathML in both languages; Vietnamese concept/title/prompt contain no leftover English authored copy.
  3. Switching language with an entered draft preserves the selected exercise, draft value, preview and confirmation; switching back restores localized copy with the draft intact.
  4. Preview/submit grading stays canonical English and persisted `attempts.exercise` JSON remains the canonical English exercise snapshot with no `vi` metadata or hidden templates.
- **R02 checks:**
  1. Typing a Tutor draft, previewing and confirming it, then switching English -> Vietnamese -> English keeps the same draft on the same session, revision and item.
  2. When a language reload returns a different item/revision/phase, the new item must not inherit the old draft; restart/continue still clear drafts as before.
  3. Tutor snapshot privacy, canonical persisted English attempts and existing duplicate/stale/Unverified behavior remain unchanged.
- **Evidence required:** per-check PASS/FAIL/NOT RUN with exact commands and actual output in `test-report.md`; full workspace gates on the final tree; native Windows/WebView2 recheck of Practice and Tutor language switching recorded or marked `NOT RUN` with reason.

### M5-AC8 (T6 review fix R03) — pending mutation and language refresh coordination (added 2027-01-01)

Derived from [review-t6.md](review-t6.md) M5-T6-R03.

- **R03 checks:**
  1. With optional hint phrasing pending (deferred submit promise), switching to Vietnamese and refreshing the committed revision before the submit resolves must keep Vietnamese authored content, show the editable incorrect answer, show attempt feedback and leave no stale confirmation, in both response orders (refresh first and submit first).
  2. An older language refresh (older session id or revision) resolving after a newer committed mutation must not regress the session; the component fetches the current-language snapshot for the newer revision.
  3. Pending restart and continue responses localized in the previous language must not overwrite the latest language or lose the mutation's normal draft-clearing/focus behavior.
  4. The existing new-item clearing test must remain green, and backend order (commit before awaiting optional phrasing) must be pinned with a gated fake `LlmClient`.
  5. Full workspace gates pass and evidence is recorded in `test-report.md`; native Windows/WebView2 recheck remains required before sign-off.
