# M3: Practice

## What this module does

M3 turns the math checker from M2 into a complete practice loop inside the desktop
app. It loads a small validated catalog of derivative exercises, shows each exercise
in a **Practice** view, previews how the learner's typed math will be read, confirms
the interpreted formulas and checks the answer. Correct answers show numerical
evidence, wrong answers show a counterexample or the specific guided step that needs
work, written attempts are saved only after the database commit succeeds, and the
attempt can be reopened with the database. Practice works with Ollama stopped and uses
the Dusk theme in dark mode with a readable light mode.

## How it works

```mermaid
flowchart TD
    CONTENT["content/derivatives.json\n4 exercises, 4 forms"] --> CATALOG["tutor-core practice.rs\nvalidate IDs, grammar, intervals, functions"]
    CATALOG --> LIST["Tauri list_practice_exercises"]
    LIST --> UI["React PracticeView\nask, named fields, KaTeX preview"]

    UI -->|"Preview: exerciseId + answers"| PREVIEW_CMD["Tauri preview_practice_answer"]
    PREVIEW_CMD --> PREVIEW["tutor-core preview\nnormalize + token-to-LaTeX"]
    PREVIEW -->|"normalized + display fields"| UI
    PREVIEW -->|"malformed field error"| UI

    UI -->|"Confirm then Check"| SUBMIT_CMD["Tauri submit_practice_answer\n+ overlapping guard"]
    SUBMIT_CMD --> GRADE["tutor-core submit\nM2 numerical grade"]
    GRADE --> INSERT["SQLite transaction\ninsert attempts row"]
    INSERT -->|"commit + attemptId"| UI
    INSERT -->|"DB_BUSY / error"| UI
    UI -->|"draft preserved + Retry"| SUBMIT_CMD

    UI --> THEME["Dusk tokens + solid form/math surfaces\nstarfield only in hero"]
```

The catalog is validated once before content is served. Preview and grading both go
through the M2 normalization path, so the learner sees the same expression that will
be graded. Display math is produced from the validated tokens (not raw learner HTML)
and rendered by the existing KaTeX component. Editing any field throws away the old
preview and confirmation, so a stale formula cannot be submitted. Submission calls
the M2 checker in `tutor-core`, inserts one row in the existing `attempts` table in a
single transaction, and returns the saved attempt ID only after commit. React shows
success only when that ID arrives. If the write fails, the draft and confirmation stay
on screen with a retry button. `Next exercise` advances explicitly and resets the form.

## Main files

| Path | Purpose |
| --- | --- |
| `content/derivatives.json` | Reviewed derivative exercises for direct, product, quotient and composition forms, with stable IDs, intervals, seed and allowed functions |
| `crates/tutor-core/src/practice.rs` | Catalog parsing/validation, token-to-LaTeX display math, field preview, grading delegation to M2, typed errors, attempt persistence and verdict serialization |
| `crates/tutor-core/src/math.rs` | M2 checker plus additive serde derives so verdicts, stages and counterexamples can be stored as JSON evidence |
| `crates/tutor-core/src/lib.rs` | Exports the M3 practice API from `tutor-core` |
| `crates/tutor-core/tests/practice_catalog.rs` | Catalog validation, invalid content and display-math tests |
| `crates/tutor-core/tests/practice_core.rs` | Preview, direct/guided grading, field errors, persistence, reopen and locked-database tests |
| `src-tauri/src/commands.rs`, `src-tauri/src/lib.rs` | Thin Tauri commands `list_practice_exercises`, `preview_practice_answer`, `submit_practice_answer`, `ApiError.field` and duplicate-submission guard |
| `src/components/PracticeView.tsx` | Practice UI: exercise header, named fields, Preview/Confirm/Check/Next, field errors, counterexample display, save-failure retry and duplicate-click guard |
| `src/components/PracticeView.test.tsx` | Component tests for preview/KaTeX, stale edit invalidation, outcomes, retry, duplicate clicks and catalog retry |
| `src/api.ts`, `src/types.ts`, `src/messages.ts` | Frontend invokes, DTO types and English guidance for practice error codes |
| `src/App.tsx`, `src/components/Icons.tsx` | Workspace navigation entry for Practice and lazy-loaded view |
| `src/styles.css` | Dusk dark/light tokens, calm solid Practice surfaces and hero-only starfield; narrow layout |
| `src/theme-palette.test.ts` | Token, contrast and decorative-scope guardrail tests |
| `docs/modules/M3/design.md`, `design-approval.md` | Approved design and mid-build Dusk theme addendum |
| `docs/modules/M3/test-plan.md`, `test-report.md`, `evidence/` | QA plan, actual evidence and native walkthrough artifacts |

## Technical decisions

- **One core path for preview and grading.** Both call the M2 normalizer, so the
  interpreted preview cannot disagree with what the checker parses. The alternative
  (normalizing again in React or duplicating a parser) was rejected because preview
  and grading could drift.
- **Preview is separate from submission.** Preview returns a typed error with the
  offending field so the learner can fix syntax before checking. Submitting malformed
  text still returns an M2 `Unverified` verdict and saves the attempt with its field;
  this preserves M2's three-verdict contract and records what happened.
- **Structured named fields per rule.** Direct uses `answer`; product and quotient use
  `u`, `v`, `uPrime`, `vPrime`, `result`; composition uses `outer`, `inner`,
  `outerPrime`, `innerPrime`, `result`. The catalog's `inputForm` selects the exact
  field set; extra or missing fields are rejected.
- **Safe token-to-LaTeX display.** Display math is built from validated tokens, maps
  approved functions to LaTeX macros and preserves parentheses. Raw learner text is
  never passed as HTML. Alternative (a second math renderer) would duplicate M1's
  KaTeX component.
- **Persist a snapshot plus evidence in one transaction.** Each attempt row stores the
  concept ID, serialized exercise snapshot (including seed and interval), raw named
  answers, verdict name, serialized verdict evidence, `hint_level = 0` and
  `error_ids = NULL`. The attempt ID is returned only after commit and the UI never
  shows success before then. M4 can add mastery updates to the same transaction later.
- **Thin Tauri boundary with a guard.** Commands only load the built-in catalog,
  translate typed errors to stable codes and call `tutor-core`; blocking DB work runs
  on `spawn_blocking`. An atomic guard rejects overlapping submissions in addition to
  the UI's disabled state, so double-clicks cannot create two attempts. Alternative
  (business logic in Tauri) would break the project boundary.
- **Dusk theme with solid reading surfaces.** Dark tokens follow Kai's reference
  (`#16112A` background, `#231B3F` surface, `#9277FF` violet, `#FF7EB8` pink,
  `#F4EFFF` text); light mode uses calibrated purple-accented tokens. Starfield dots
  exist only on the Practice hero, not on inputs, preview, result or math surfaces.
  Contrast and decorative-scope tests guard both themes. The alternative (stars or
  gradients behind content) was rejected because it distracts from reading math.
- **English UI and error guidance.** Stable codes (`EXERCISE_NOT_FOUND`,
  `INVALID_PRACTICE_REQUEST`, `INVALID_PRACTICE_EXPRESSION` with optional `field`,
  `CONTENT_CATALOG_INVALID`, existing `DB_*` codes) map to plain English messages.
  No i18n framework was added.

## How to run and verify

From the repository root on Windows, set the D-drive toolchain paths from
[M1 environment](../M1/environment.md):

```powershell
$env:CARGO_HOME = 'D:\DevTools\Rust\cargo'
$env:RUSTUP_HOME = 'D:\DevTools\Rust\rustup'
$env:NPM_CONFIG_CACHE = 'D:\DevTools\Caches\npm'
$env:TEMP = 'D:\DevTools\Temp'
$env:TMP = 'D:\DevTools\Temp'
$env:PATH = 'D:\DevTools\Rust\cargo\bin;' + $env:PATH

cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
npm run lint
npm run typecheck
npm run build
npm test
```

Expected at the M3 QA time (2026-12-20): all commands exit 0; `cargo test` runs 94
tests (7 desktop + 29 `tutor-core` unit + 21 `llm_mock` + 7 checker + 9 decomposition
+ 8 normalization + 2 review regressions + 6 practice catalog + 5 practice core) with
0 failures; `npm test` runs 71 tests in 8 files. Focused commands:

```powershell
cargo test --locked -p tutor-core --test practice_catalog       # 6 passed
cargo test --locked -p tutor-core --test practice_core          # 5 passed
cargo test --locked -p ai-math-tutor-desktop                    # 7 passed
npm test -- src/components/PracticeView.test.tsx                # 5 passed
npm test -- src/theme-palette.test.ts                           # 3 passed
```

To try the app manually:

```powershell
$env:TUTOR_DB_PATH = 'D:\DevTools\Logs\M3-native-qa\practice.sqlite3'
npm run tauri -- dev
```

Open **Practice**. With Ollama stopped or running, enter `2x` for `Derivative of x
squared`, click **Preview**, confirm `2 ⋅ x`, click **Confirm formulas**, then **Check
answer**. It should show the saved attempt ID and 20 valid points. Edit to `x`,
preview, confirm and check: it should show a sampled counterexample. Click **Next
exercise** for `x sin(x)`, enter a wrong `u'`, preview/confirm/check and see the `u'`
field identified. Native evidence from the QA run is in
[docs/modules/M3/evidence](evidence/) with the saved attempt transcript in
[attempts-after-reopen.txt](evidence/attempts-after-reopen.txt); the full QA record is
in [test-report.md](test-report.md).

## Limits and remaining issues

- `Verified` means a numerical match on the 20 seeded points inside the exercise
  interval, not a symbolic proof, and the tolerance values remain uncalibrated.
- The M3 catalog contains four exercises covering the four input forms. The larger
  approximately-12-concept curriculum, prerequisite graph, hints and M4 mastery/error
  classification are later work; M3 leaves `mastery_events` unchanged.
- Practice is desktop-first; the native walkthrough covered Windows 11/WebView2 at
  960x640 and the minimum 720x480 window. Other platforms, full screen-reader
  traversal and native narrow dark screenshots were **NOT RUN**.
- After Check succeeds, the Check button becomes disabled and focus drops to the
  document body. Keyboard users can still Tab from the top to reach Next or edit
  fields; this is a small accessibility polish item for review.
- Error copy and all UI text are English-only by project agreement; no i18n system
  exists. The app still shows M1 foundation diagnostics alongside Practice.
- Independent Codex review and Owner/Tech Lead sign-off are required before merge or
  release; M3 is in `REVIEW`, not `DONE`.

## Possible interview questions

1. **Why keep preview and grading separate?**
   Preview validates each named field and shows the normalized text/LaTeX so the
   learner can catch a typo before committing. Check uses the same normalization path
   and M2 numerical grading. A malformed submission still becomes an `Unverified`
   verdict and is saved with its field, preserving the three-verdict contract while
   preview prevents accidental malformed checks in the normal UI flow.

2. **Why does the UI wait for an attempt ID before showing success?**
   The database is the record of what happened. `submit_practice_answer` writes the
   attempt and evidence in one SQLite transaction and returns `attemptId` only after
   commit. If the DB is busy or unavailable, the UI shows an error with retry and
   keeps the draft/confirmation, so the learner never sees a fake success or loses
   their work.

3. **Why send named fields instead of one expression for guided exercises?**
   Product, quotient and chain rules have separate steps that need separate feedback.
   Named fields let M2 check recomposition, each component derivative and the result
   independently, so an incorrect `u'` can be highlighted in the exact input field
   rather than producing a generic "wrong".

4. **How do you prevent stale confirmation and duplicate attempts?**
   Every field edit immediately clears preview, confirmation and the previous result,
   so Check stays disabled until Preview and Confirm run again. While a submission is
   in flight, the Check button is disabled and a ref/atomic guard rejects a second
   call in both React and the Tauri command layer.

5. **How does the Dusk theme stay readable without breaking focus on math?**
   Dark tokens come from Kai's Dusk reference and light tokens are calibrated
   separately; a Vitest guard computes contrast ratios for text, muted text, accents,
   borders and primary buttons in both themes (normal text >= 4.5, borders >= 3).
   Decorative starfield is restricted to the Practice hero, and inputs, preview,
   result, exercise and math surfaces stay solid with no background image or star
   animation.
