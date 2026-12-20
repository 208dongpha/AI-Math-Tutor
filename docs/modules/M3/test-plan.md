# M3: Practice test plan

Status: active spec- and design-derived QA plan; execution evidence belongs in `test-report.md`.
Author: QA, DeepSeek V4.1 Flash 1214 (OpenCode).
Branch: `feat/m3-practice`.
Sources: [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md) sections 2, 4, 10, 13;
[AGENTS.md](../../../AGENTS.md); approved [design](design.md) at `af6f6c6`;
[design approval and history](design-approval.md); Kai's mid-build Dusk theme addendum
recorded in [design-approval.md](design-approval.md).

This plan is written from the specification and approved design, not from the
implementation. M3 covers the validated derivative exercise catalog, core preview,
grading and attempt persistence, thin Tauri commands, the Practice desktop view and
the Dusk theme adaptation. M4 mastery/diagnosis, hints, retrieval and MCP remain out of
scope.

## 1. Test classification and commands

| Category | Scope | External dependency | Gate |
| --- | --- | --- | --- |
| Deterministic `tutor-core` tests | Catalog schema/validation, display math, preview normalization, M2 grading integration, attempt persistence and reopen, unavailable storage | None; no Ollama, network, Tauri or learner data | Mandatory |
| Tauri command tests | Exercise loading, preview and submission mapping, field-bearing errors, duplicate-submission guard, storage error mapping, `ApiError` serialization | Temporary local SQLite file | Mandatory |
| Frontend Vitest tests | Practice API wrappers, component state flow, KaTeX preview, field errors, save failure retry, duplicate-submit guard, navigation, theme contrast and solid-surface guardrails | jsdom; Tauri invoke mocked | Mandatory |
| Native desktop walkthrough | Real Tauri/WebView2 Practice flow with Ollama stopped, saved attempt inspected in SQLite and after reopen, responsive/narrow layout and theme readability | Windows 11 + WebView2; local temporary QA database; Ollama stopped | Mandatory for T4 |
| Static boundary review | Core owns catalog/grading/persistence; Tauri and React stay thin; no Learner mastery or M4 logic added; production Rust has no `unwrap()`/`expect()` on runtime input | None | Mandatory |
| Documentation review | Test plan/report, English walkthrough with seven required sections, README and STATUS accuracy, known limitations | None | Mandatory for T4 |

Commands to run for each completed feature and for final QA:

```powershell
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
npm run lint
npm run typecheck
npm run build
npm test
```

Environment paths for this machine follow [M1 environment](../M1/environment.md): set
`CARGO_HOME`, `RUSTUP_HOME`, `NPM_CONFIG_CACHE`, `TEMP` and `TMP` to D-drive locations
and prepend `D:\DevTools\Rust\cargo\bin` to `PATH`.

## 2. Acceptance criteria and verification matrix

### M3-AC1 (T1) — validated exercise catalog

- **Type:** Deterministic Rust tests.
- **Planned checks:**
  1. The bundled `content/derivatives.json` loads and exposes direct, product, quotient
     and composition exercises with stable IDs, concept references, finite ordered
     intervals, sampling seed, variable/outer variable, allowed functions and
     reproducible order.
  2. Each exercise's function and grammar validate against the declared variable and
     allowed function subset before serving content.
  3. Duplicate exercise IDs and duplicate concept IDs are rejected with distinct errors.
  4. Unknown concept references and malformed IDs are rejected.
  5. Unknown or duplicate allowed functions, malformed exercise functions, unsupported
     constants/functions and invalid variable grammar are rejected.
  6. Non-finite, equal or reversed intervals are rejected; composition requires an outer
     variable while non-composition forms reject it.
  7. Missing/empty sections, unsupported catalog version and invalid JSON are rejected.
  8. Display math is generated from validated tokens, preserves parentheses and grouping,
     maps approved functions to LaTeX macros, and never passes raw markup through.

### M3-AC2 (T2) — preview, grading and attempt persistence

- **Type:** Deterministic Rust tests using temporary SQLite databases.
- **Planned checks:**
  1. Preview returns the same exercise ID, named fields in a stable order, canonical
     normalized expressions and display math for `2x` (`2 * x`, `2 \cdot x`) and grouped
     answers such as `(x+1)(x-1)`.
  2. Preview rejects missing or unexpected answer fields with a malformed-request error
     and an unknown exercise with `EXERCISE_NOT_FOUND`.
  3. Malformed or unsupported expressions on preview return a typed error naming the
     offending field (`INVALID_PRACTICE_EXPRESSION` plus field), including composition
     outer-variable mistakes.
  4. Owner example: `direct-square` with `2x` verifies with numeric evidence on 20 valid
     points; a second submission of `x` returns `Incorrect` with a finite sampled
     counterexample; both attempts are persisted and survive closing and reopening the
     database.
  5. Guided product, quotient and composition submissions verify correct decompositions,
     accept valid alternate decompositions, and return `Incorrect` with the failing
     component stage for a wrong component derivative or result.
  6. Malformed submissions are still graded as `Unverified` (not rejected) and record
     the offending field and stage; evidence is persisted.
  7. Attempt rows store the concept ID, exercise snapshot (including seed and interval),
     submitted named answers, verdict, evidence, `hint_level = 0` and `error_ids = NULL`;
     no mastery row is written by M3.
  8. An unavailable/locked database returns `DB_BUSY` without writing a row; unlock
     leaves the database usable.
  9. Production practice code has no `.unwrap()`/`.expect()` on runtime input and no
     Tauri, network or LLM dependency in `tutor-core`.

### M3-AC3 (T3) — Tauri boundary and Practice desktop UI

- **Type:** Tauri command unit tests, React Testing Library/Vitest tests and native
  Windows walkthrough.
- **Planned checks:**
  1. Tauri commands load the validated catalog, preview named answers, submit and save
     attempts, returning the committed `attemptId` only after persistence.
  2. Errors keep stable codes and English guidance: `EXERCISE_NOT_FOUND`,
     `INVALID_PRACTICE_REQUEST`, `INVALID_PRACTICE_EXPRESSION` with optional `field`,
     `CONTENT_CATALOG_INVALID` and existing `DB_*`/`INVALID_CONFIG` codes.
  3. Overlapping submissions are rejected by the command boundary guard and the guard
     releases after failure/success.
  4. The Practice view is reachable from the single labeled workspace navigation; the
     view loads exercises lazily and offers a load-error retry.
  5. Exercise title, prompt, function, interval and allowed functions are shown; the
     function and previewed formulas render through the existing KaTeX renderer.
  6. The direct form collects the answer; product/quotient/composition forms collect
     their named fields. Editing any field invalidates the preview and confirmation so a
     stale confirmed formula cannot be submitted.
  7. Preview shows interpreted formulas and normalized text; Check answer stays disabled
     until the current preview is confirmed.
  8. Success is shown only after the submission resolves with a saved attempt ID.
     Verified shows valid points; Incorrect shows stage/counterexample (finite or
     undefined); Unverified shows the reason and highlights the offending field.
  9. A malformed preview response highlights the offending field with `aria-invalid` and
     an error message.
  10. Duplicate in-flight Check answer clicks invoke submission once.
  11. A storage failure displays a visible error and retry action, preserves the draft
      and confirmation, and does not show a saved attempt until retry succeeds.
  12. Next exercise advances explicitly and resets draft, preview, confirmation and
      result; no automatic advance occurs after checking.
  13. Labels are associated with inputs for keyboard operation and Tab navigation;
      narrow/mobile layout keeps fields and results usable without horizontal page
      overflow.
  14. Practice works with Ollama stopped; no status or diagnostic call is required.

### M3-AC4 (T4) — verification, native walkthrough and handoff

- **Type:** Manual/automated native Windows run, gate logs and document review.
- **Planned checks:**
  1. Run the real Tauri desktop app with `TUTOR_DB_PATH` pointing to a fresh QA database
     and Ollama stopped.
  2. Complete the Owner acceptance example in the native app: `direct-square` with `2x`
     verified and `x` incorrect; confirm the UI shows the preview and counterexample.
  3. Advance to a guided exercise, submit an incorrect component derivative and confirm
     the UI identifies the relevant component field.
  4. Inspect the SQLite `attempts` rows saved by the same run, close the app, reopen the
     database and confirm the rows persist with snapshots, answers, verdicts and
     evidence.
  5. Capture native screenshots for practice flow, wrong guided field, Dusk dark/light
     readability and narrow layout as available; record any capability not captured as
     NOT RUN.
  6. Run all quality gates on the final product commit; record exit codes, test counts and
     log paths.
  7. Write `test-report.md` using `PASS`/`FAIL`/`NOT RUN` with actual commands/output,
     write the English seven-section `walkthrough.md`, update README and STATUS to
     `REVIEW` with Codex as next actor, commit and push, and notify Codex through Herdr.
  8. Do not merge or mark M3 `DONE`; independent Codex review and Owner sign-off remain
     required.

### M3-AC5 — Dusk theme addendum

- **Type:** CSS token assertions, contrast computation and native/visual inspection.
- **Planned checks:**
  1. Dark theme exposes the requested Dusk palette tokens: `#16112A` background,
     `#231B3F` surface, `#9277FF` primary violet, `#FF7EB8` pink accent and `#F4EFFF`
     text, with mapped component tokens.
  2. Dark theme contrast for body text, muted text, primary button label, accent/pink
     eyebrows and status colors meets the recorded thresholds; focus outlines remain
     visible.
  3. Light mode remains readable with calibrated purple-accented tokens and meets the same
     contrast thresholds.
  4. Starfield/dotted decoration appears only in non-reading areas (Practice hero);
     inputs, previews, results, exercise/math reading surfaces and application panels
     remain calm solid surfaces; no animated starfield/twinkle rule exists.
  5. The Practice view is checked in both themes and at narrow width in the native app
     or browser preview where native resize/theme inspection is limited.

## 3. Mandatory failure-path matrix

| ID | Failure scenario | Trigger | Expected |
| --- | --- | --- | --- |
| **M3-FP-01** | Invalid catalog content | Duplicate IDs, unknown concept/function, bad grammar/interval, wrong version/JSON | Typed `CatalogError`; built-in load fails closed; UI shows catalog error with retry |
| **M3-FP-02** | Malformed preview expression | Missing parenthesis, unknown function, wrong outer variable | `INVALID_PRACTICE_EXPRESSION` with offending `field`; UI highlights that field; no confirmation/check available |
| **M3-FP-03** | Malformed submitted expression | Bypass preview or bad component on submit | M2 `Unverified` verdict with `field` and stage, still persisted; UI highlights field and shows reason |
| **M3-FP-04** | Unknown exercise or malformed request | Unknown ID, missing/extra answer field | `EXERCISE_NOT_FOUND` / `INVALID_PRACTICE_REQUEST`; no database write |
| **M3-FP-05** | Storage unavailable/busy | Locked database or write failure | No row committed; `DB_BUSY`; UI preserves draft/confirmation, shows retry, no success until saved |
| **M3-FP-06** | Stale confirmation after edit | Edit any field after Preview/Confirm | Preview/confirmation cleared; Check disabled until re-preview and re-confirm |
| **M3-FP-07** | Duplicate in-flight submission | Double click/press Check answer | One submit invocation; duplicate ignored while in flight and at command guard |
| **M3-FP-08** | Ollama stopped | Stop Ollama, open Practice and complete flow | Practice loads, previews, checks and saves without Ollama; no diagnostic required |
| **M3-FP-09** | Catalog load failure | Invalid content or command error | Practice shows visible error and Try again reloads |
| **M3-FP-10** | Theme regression | Starfield/gradient on reading/form surfaces, low contrast, animated starfield | Guardrail tests fail; palette contrast thresholds hold; decoration only in hero/non-reading area |

## 4. Evidence required in `docs/modules/M3/test-report.md`

QA must record:

1. Tested commit SHA, branch, UTC timestamp, QA agent, OS and tool versions.
2. Per acceptance criterion `M3-AC1`..`M3-AC5` and failure path `M3-FP-01`..`M3-FP-10`:
   `PASS`, `FAIL` or `NOT RUN`, exact command/steps and actual output.
3. Owner acceptance example native evidence: screenshots/paths, saved SQLite attempt rows
   and reopen verification, and confirmation that Ollama was stopped during the run.
4. Exact workspace gate commands and exit codes, Rust and frontend test counts.
5. Dusk palette hex tokens, contrast results, surface guardrails and visual/native check
   evidence.
6. Limitations and items not run, including `Verified` as numerical evidence rather than
   proof and any native capabilities not captured.
7. A statement that this report is Developer/QA evidence, not independent approval;
   Codex review and Owner/Tech Lead sign-off remain required.

## 5. Definition of Done for M3 QA

- All M3 acceptance criteria and failure paths are `PASS` with actual evidence, or any
  `FAIL` is reported with `ID, severity, steps, expected, actual, commit`.
- All required workspace gates pass on the pushed branch.
- Native walkthrough and saved attempt from the same run are recorded, or any unrun
  element is explicitly reported as `NOT RUN` with the reason.
- `test-plan.md`, `test-report.md`, English `walkthrough.md` (all seven required
  sections), README and STATUS are accurate and complete.
- Independent review by Codex and Owner/Tech Lead sign-off remain required; QA does not
  approve its own implementation, merge, or mark M3 `DONE`.
