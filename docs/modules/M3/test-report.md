# M3: Practice test report

Date: 2026-12-20 (UTC QA run recorded around `2026-12-20T10:00Z`).
QA executor: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA executor for M3.
Tested product code SHA: `33e6b64b2e147ac5dc221dd0702d27f6481e713c` on
`feat/m3-practice` (UI commit; code identical to the final docs/evidence commit).
Branch: `feat/m3-practice`.
Sources: approved [design](design.md) at `af6f6c6`,
[design approval and Dusk addendum](design-approval.md), [test plan](test-plan.md)
and [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md) sections 2, 4, 10, 13.
Environment: Windows 11 Pro 22631, AMD Ryzen 5 4600H, 15.4 GiB RAM, Rust 1.100.1,
Cargo 1.100.1, Node 24.16.0, npm 11.15.0, WebView2 native Tauri window.

M3 commits tested: `657ec46` catalog, `59a235e` core preview/grade/persist,
`39077d0` Tauri commands, `777cf06` Dusk palette, `33e6b64` Practice workspace.

This report is Developer/QA execution evidence, not independent approval. Codex
independent review and Owner/Tech Lead sign-off remain required; M3 is not `DONE`.

## 1. Acceptance criteria

| ID | Status | Command / steps | Actual result |
| --- | --- | --- | --- |
| M3-AC1 (T1) | PASS | `cargo test --locked -p tutor-core --test practice_catalog` (log `M3-t1-practice-catalog-tests.txt`); full gates `M3-t1-gates-20261220.txt` | 6 passed, 0 failed. Built-in catalog has 4 exercises in reproducible order with all four input forms (`direct`, `product`, `quotient`, `composition`), 4 concepts, seed 42 and composition outer variable `t`. Tests reject duplicate exercise/concept IDs, unknown concepts, invalid IDs, unknown/duplicate functions, invalid grammar/functions/constants, invalid intervals, missing/unexpected outer variables, empty sections, unsupported version and malformed JSON. Display math preserves grouping, maps approved functions to LaTeX macros and rejects raw markup passthrough. |
| M3-AC2 (T2) | PASS | `cargo test --locked -p tutor-core --test practice_core` (log `M3-t2-practice-core-tests.txt`); full gates `M3-t2-gates-20261220.txt` | 5 passed, 0 failed. Preview normalizes `2x` to `2 * x` / `2 \cdot x`, preserves grouped display, and identifies malformed/unsupported fields (`vPrime`, `u`, `outer`). Direct grading persists `Verified` (20 valid points), `Incorrect` (finite counterexample) and `Unverified` (malformed field), with rows surviving database reopen. Guided product/quotient/composition tests verify correct and alternate decompositions, wrong component stages (`uDerivative`, `vDerivative`, `OuterDerivative`), malformed guided submissions as persisted `Unverified`, saved snapshots (seed/interval), named answers and fields. Locked database returns `DB_BUSY` with 0 rows and recovers after unlock. No M4 mastery update exists in M3 code. |
| M3-AC3 (T3) | PASS | Tauri: `cargo test --locked -p ai-math-tutor-desktop` (log `M3-t3a-tauri-tests.txt`); frontend: `npm test` (`M3-t3b-tests.txt` / final gates); native walkthrough in section 2 | Tauri desktop tests 7 passed (including `practice_commands_load_preview_and_identify_fields` and `practice_submission_commits_and_maps_storage_and_guard_errors`), covering catalog/preview/submission, `ApiError.field`, stable codes and overlapping-submit guard. Frontend 71 tests in 8 files passed, including Practice view tests for preview/KaTeX, confirm gating, stale-edit invalidation, verified/incorrect/guided-field outcomes, malformed field highlighting, single submit under duplicate clicks, DB failure retry preserving draft/confirmation, catalog retry, explicit Next reset and App navigation into Practice. Native Windows walkthrough completed resume without Ollama, malformed-field highlighting, guided wrong `u'` field, DB_BUSY retry, all four forms, keyboard Tab/Enter flow, light/narrow layout and 7 persisted attempts. |
| M3-AC4 (T4) | PASS | Native walkthrough section 2; final gates section 4; document review | Real Tauri app ran with Ollama stopped and QA database `D:\DevTools\Logs\M3-native-qa\practice.sqlite3`. Native window screenshots and SQLite rows are archived in [evidence](evidence/) and `attempts-after-reopen.txt` (7 attempts, `integrity_check=ok`, `mastery_events=0`). All workspace gates pass on final tree; log `D:\DevTools\Logs\M3-t4-final-gates-20261220.txt`. README, STATUS (`REVIEW`, next actor Codex) and seven-section English walkthrough are updated. |
| M3-AC5 (Dusk) | PASS | `npm test -- src/theme-palette.test.ts` (log `M3-dusk-palette-tests.txt`) and final `npm test`; native dark/light/narrow walkthrough | 3 palette tests pass. Dark tokens are exactly `--dusk-bg:#16112a`, `--dusk-surface:#231b3f`, `--dusk-primary:#9277ff`, `--dusk-pink:#ff7eb8`, `--dusk-text:#f4efff` mapped to `--bg/--surface/--text/--accent/--accent-pink`. Both themes pass contrast assertions (normal text >= 4.5, border >= 3, primary button >= 4.5). Starfield rules exist only on `.practice-hero::before`; inputs, preview/result/exercise/form/math surfaces have no background-image and no star/twinkle animation. Native computed styles: dark body `rgb(22,17,42)` / text `rgb(244,239,255)`, light body `rgb(247,243,255)`, preview background `rgb(255,255,255)` with `background-image:none`; narrow 720x480 has no horizontal overflow. Screenshots `native-02`, `native-12`, `native-14`, `native-15`. |

## 2. Owner acceptance example and native desktop walkthrough (T4)

Method: `npm run tauri -- dev` launched the real Windows Tauri/WebView2 app with
`TUTOR_DB_PATH=D:\DevTools\Logs\M3-native-qa\practice.sqlite3` and a WebView2 DevTools
port for DOM observation/keyboard events; screenshots are native window captures. Ollama
was stopped before launch (`Get-Process` showed no `ollama`/`ollama app` and
`http://127.0.0.1:11434/api/tags` timed out); the Overview showed **Not connected**
(`evidence/native-01-overview-ollama-stopped.png`). Ollama was restored to running
(`GET /api/tags` returned 200 with `qwen3.5:4b`) after QA.

1. **Direct preview and verified attempt (#1).** Opened Practice; all four exercises
   loaded without Ollama (Exercise 1 of 4, `f(x) = x²` rendered by KaTeX; 1 `.katex`
   node). Entered `2x`, Preview showed interpreted formula `2 ⋅ x` (KaTeX) and normalized
   `2 * x`; Confirm enabled Check; edit to `2x+0` removed the preview/confirmation and
   disabled Check; re-entered `2x`, Preview, Confirm, Check → **SAVED ATTEMPT #1**,
   Verified, "Numerical match on 20 valid points." (`native-03-preview-2x.png`).
2. **Incorrect direct attempt (#2).** Edited to `x`; prior result cleared; Preview
   interpreted `x`; Confirm; Check → **SAVED ATTEMPT #2**, Incorrect, sample x
   `0.48312975754364684`, expected `0.9662595150872937`, actual
   `0.48312975754364684` (`native-05-incorrect-attempt2.png`).
3. **Malformed preview field.** Advanced explicitly to product `x sin(x)`; entered
   `v' = cos(` → visible error "v': One expression could not be read. Check the
   highlighted field and preview again."; `#practice-field-vPrime` had
   `aria-invalid="true"` and `aria-describedby="practice-field-vPrime-hint
   practice-field-vPrime-error"`; Confirm and Check stayed disabled
   (`native-06-malformed-preview-field.png`).
4. **Guided wrong component derivative (#3).** Submitted product with `u=x`,
   `v=sin(x)`, `u'=2` (wrong), `v'=cos(x)`, result `sin(x) + x*cos(x)` → **SAVED ATTEMPT
   #3**, Incorrect: "Check u': mismatch at stage u'. Sample x
   `0.48312975754364684` Expected `1` Actual `2`". `#practice-field-uPrime` reported
   `aria-invalid="true"` and still held `2` (`native-07-guided-wrong-uprime.png`).
5. **Quotient with storage failure and retry (#4).** Advanced to quotient; a Python
   `BEGIN IMMEDIATE` connection locked the QA database while Check ran. In-flight state
   showed "Checking and saving attempt…" with inputs and Check disabled. After the 5 s
   busy timeout the UI showed "Attempt was not saved / The database is busy. Close
   another process using the same file and retry. / Code: DB_BUSY" with **Retry saving
   attempt**; draft values, confirmed preview and enabled inputs were preserved and no
   saved attempt appeared (`native-08-save-failure-retry.png`). After lock release,
   Retry → **SAVED ATTEMPT #4**, Verified, 20 valid points
   (`native-09-quotient-verified-attempt4.png`).
6. **Composition and explicit Next (#5).** Advanced to `sin(x^2)`; fields were labeled
   `Outer h(t)`, `Inner g(x)`, `Outer derivative h'(t)`, `Inner derivative g'(x)`,
   `Result`; valid decomposition verified → **SAVED ATTEMPT #5**, Verified
   (`native-10-composition-verified-attempt5.png`). Next wrapped to Exercise 1 of 4 and
   reset draft/preview/confirmation/result with Check disabled.
7. **Direct verified screenshot and reload (#6).** Entered `2x` on the reset direct
   exercise and saved **SAVED ATTEMPT #6**, Verified (`native-11-direct-verified-attempt6.png`).
8. **Keyboard operation (#7).** With focus on the Answer input, inserted `2x`, then used
   Tab and Enter through Preview → Confirm formulas → Check answer. Focus rings reported
   `solid 2px`; preview, confirmation and **SAVED ATTEMPT #7** (Verified, 20 valid
   points) completed using keyboard events only. After submission, disabling the focused
   Check button left focus on the document body; Tab from the body reached the titlebar
   controls and sidebar again (noted as a minor polish item, not an acceptance blocker).
9. **Dusk light theme and narrow layout.** Switched to Light in Settings and returned to
   Practice: computed body background `rgb(247,243,255)` (`#f7f3ff`), text
   `rgb(26,19,48)` (`#1a1330`), solid white surfaces/preview (`background-image:none`),
   hero-only radial starfield (`native-12-practice-light.png`). Resized the native window
   to 720x480 (content viewport 704x471): sidebar collapsed to an icon rail, fields
   stacked to one column, buttons and preview wrapped; `documentElement.scrollWidth` 704
   equaled `clientWidth` 704 (`overflowX=false`). Screenshots
   `native-14-practice-light-narrow-720x480.png` and
   `native-15-practice-light-narrow-form.png`. Dark tokens were rechecked before closing
   (body `rgb(22,17,42)`, text `rgb(244,239,255)`).
10. **Saved attempts after closing and reopening.** Closed the app through its window
    Close button, then reopened the SQLite file with a new Python connection:
    `PRAGMA integrity_check = ok`, **7 attempts** (ids 1-7), `hint_level=0`,
    `error_ids=NULL`, `mastery_events` rows = 0. Attempt 1 is direct `2x` Verified 20
    points; attempt 2 is direct `x` Incorrect with the sampled counterexample; attempt 3
    is product `u'=2` Incorrect stage `uDerivative`; attempt 4 is quotient Verified;
    attempt 5 is composition Verified; attempts 6-7 are direct `2x` Verified. Exercise
    snapshots include function, seed 42 and intervals. Full transcript:
    [evidence/attempts-after-reopen.txt](evidence/attempts-after-reopen.txt).

### Dusk palette evidence

| Theme | Token pair | Measured contrast | Requirement |
| --- | --- | --- | --- |
| Dark | `--text` `#f4efff` on `--bg` `#16112a` / surface `#231b3f` | 16.24 / 14.34 | >= 4.5 |
| Dark | `--muted` `#cfc3f0` on bg / surface | 11.08 / 9.78 | >= 4.5 |
| Dark | `--accent` `#9277ff` on bg / surface | 5.49 / 4.85 | >= 4.5 |
| Dark | `--accent-pink` `#ff7eb8` on bg / surface | 7.78 / 6.87 | >= 4.5 |
| Dark | `--border` `#7a6bb5` on surface / bg | 3.54 / 4.01 | >= 3 |
| Dark | `--on-primary` `#16112a` on `--primary-bg` `#9277ff` | 5.49 | >= 4.5 |
| Light | `--text` `#1a1330` on `--bg` `#f7f3ff` / surface `#ffffff` | 16.29 / 17.80 | >= 4.5 |
| Light | `--muted` `#4d4468` on bg / surface | 8.21 / 8.97 | >= 4.5 |
| Light | `--accent` `#5a43c4` on bg / surface | 6.33 / 6.92 | >= 4.5 |
| Light | `--accent-pink` `#a82c68` on bg / surface | 5.96 / 6.51 | >= 4.5 |
| Light | `--border` `#6b5b95` on surface / bg | 5.91 / 5.41 | >= 3 |
| Light | `--on-primary` `#ffffff` on `--primary-bg` `#5a43c4` | 6.92 | >= 4.5 |

Palette tokens live in `src/styles.css`; `src/theme-palette.test.ts` guards tokens,
contrast thresholds and starfield scope. No Polymet branding/layout was added.

## 3. Mandatory failure-path matrix

| ID | Status | Evidence |
| --- | --- | --- |
| M3-FP-01 | PASS | `practice_catalog` tests cover duplicate IDs, unknown reference/function, invalid grammar/interval/version/JSON; `PracticeView` test `shows a catalog load error with a retry action` covers visible `CONTENT_CATALOG_INVALID` and Try again reload. |
| M3-FP-02 | PASS | `preview_normalizes_displays_and_identifies_bad_fields` plus native product `v' = cos(` check: `INVALID_PRACTICE_EXPRESSION` with `field=vPrime`; native UI highlighted `#practice-field-vPrime`, disabled Confirm/Check. |
| M3-FP-03 | PASS | `malformed_guided_submission_keeps_unverified_verdict_and_names_field` (persisted `Unverified` with `field=vPrime`, stage `VDerivative`); Practice view test `identifies a malformed preview field`; frontend `PracticeResult` renders field error and `aria-invalid` for unverified submissions. |
| M3-FP-04 | PASS | Core `preview_normalizes_displays_and_identifies_bad_fields` rejects missing/extra fields with `MalformedRequest` and unknown exercise `missing` with `EXERCISE_NOT_FOUND`; Tauri command test maps `ApiError.field`; no storage path for preview. |
| M3-FP-05 | PASS | Core `unavailable_database_returns_busy_without_saving_and_preserves_database`; Tauri `practice_submission_commits_and_maps_storage_and_guard_errors`; frontend `prevents duplicate in-flight submissions, preserves the draft on save failure and retries`; native quotient DB lock + retry attempt #4 evidence (`native-08`, `native-09`). |
| M3-FP-06 | PASS | Frontend test edits `2x` to `2x+0` after confirmation and asserts preview removed/Check disabled; native step 1 observed `previewExists=false`, `confirmedText=false`, `checkDisabled=true` after edit. |
| M3-FP-07 | PASS | Frontend `fireEvent.click` twice on Check produces one submit call; Tauri `PracticeSubmissionGuard` rejects overlapping submissions with `INVALID_PRACTICE_REQUEST` and releases after completion; native in-flight state showed inputs/Check disabled. |
| M3-FP-08 | PASS | Native walkthrough ran with Ollama stopped (`native-01` shows Not connected) through all previews, checks, retry and 7 saved attempts; no diagnostic/Ollama command is invoked by Practice. |
| M3-FP-09 | PASS | Frontend catalog error test (`Try again` reloads exercises); Tauri `map_catalog` maps invalid catalog to `CONTENT_CATALOG_INVALID`. |
| M3-FP-10 | PASS | `theme-palette.test.ts` 3 tests; native light/dark/narrow computed styles and screenshots; no background-image or star animation on form/preview/result/math surfaces; hero-only starfield. |

## 4. Commands actually run for final QA

Full logs: `D:\DevTools\Logs\M3-t4-final-gates-20261220.txt` (final QA) plus feature
logs `M3-t1-gates-20261220.txt`, `M3-t2-gates-20261220.txt`,
`M3-t3a-gates-20261220.txt`, `M3-dusk-theme-gates-20261220.txt`,
`M3-t3b-gates-20261220.txt`.

```text
Cargo env: CARGO_HOME/RUSTUP_HOME on D; PATH includes D:\DevTools\Rust\cargo\bin
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 94 tests passed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm run build                                                     exit 0 (chunk-size advisory only)
npm test                                                          exit 0, 71 tests passed in 8 files
```

Rust breakdown (94 total, 0 failed): desktop unit tests 7; `tutor-core` unit tests 29;
`llm_mock` 21; `math_checker` 7; `math_decomposition` 9; `math_normalization` 8;
`math_review_regressions` 2; `practice_catalog` 6; `practice_core` 5.
Frontend breakdown (71 total, 0 failed in 8 files): App, MathText, PracticeView,
math, styles, theme, theme-palette, vite.watch. M3 adds 13 Rust tests over the M2
baseline of 81 (6 catalog + 5 core + 2 desktop) and 9 frontend tests over the baseline
of 62 (5 PracticeView + 1 App + 3 theme-palette).

Static boundary audit: `crates/tutor-core/src/practice.rs` has 0 `.unwrap(` and 0
`.expect(` occurrences, no `reqwest`/`tokio`/`ollama`/`std::net` matches and no
`insert into mastery`; "Tauri" appears only in doc comments. Production `src-tauri`
code has no `.unwrap()`/`.expect()` (all matches are inside `#[cfg(test)]` tests).
M3 uses existing dependencies only.

## 5. Limitations and NOT RUN items

- `Verified` remains numerical evidence on 20 seeded points, not a symbolic proof;
  tolerance constants remain uncalibrated (inherited from M2).
- M3 scope is the derivative catalog (4 exercises), preview/grading/persistence,
  thin Tauri commands and Practice UI. It does not add M4 mastery updates, hints,
  diagnostics/E1-E4 classification, retrieval, chat or MCP; `mastery_events` stayed
  empty during native QA. The broader approximately-12-concept spec catalog and
  prerequisites/graph remain later-module work.
- Native walkthrough was performed on Windows 11/WebView2 only; other platforms and
  full screen-reader traversal were **NOT RUN**. Keyboard flow was checked with
  Tab/Enter and visible `solid 2px` focus rings, not with a screen reader.
- After a successful submission the focused Check button becomes disabled, so focus
  drops to the document body; keyboard users can Tab from the top to continue. This is
  recorded for review/remediation rather than hidden.
- Native narrow check used the minimum 720x480 window in Light theme; Dark narrow shares
  the same layout CSS and was covered by palette tests, not a separate native narrow
  dark screenshot.
- CI on the pushed docs commit and independent Codex review / Owner sign-off remain
  outstanding; this report does not mark M3 `DONE`.
