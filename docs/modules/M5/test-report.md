# M5: Tutor test report (T6 final QA)

Date: 2026-12-30; T6 review-fix follow-up 2027-01-01 (local time UTC+07:00).
QA executor: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `main` (main-only workflow).
Tested product code SHAs: `988f4f0` (initial T6 localization), `3bbf28e` (T6 review-fix R01 Practice display localization), `746b504` (T6 review-fix R02 Tutor draft retention), `1cfc1f8` (T6 re-review fix R03 pending mutation/language coordination).
Base before the T6 localization fix: `9ad7e03` (`docs(repo): adopt main-only workflow and update status`).
Preceding M5 integration/base commits: `91ac25a` (Riptide Tutor integration) and earlier T1-T5 history recorded in the task handoffs.

This report is Developer/QA execution evidence, not independent approval. Codex independent review and Owner/Tech Lead sign-off remain required; M5 is not `DONE`.

Environment (T6 native run): Windows 11 Pro 22631, Windows WebView2 159.0.4402.78, Rust/Cargo 1.100.1, Node 24.16.0, npm 11.15.0. Real Tauri/WebView2 desktop runs used `npm run tauri -- dev`, a WebView2 DevTools port for native DOM observation/actions, and fresh QA SQLite files under `D:\DevTools\Temp\M5-t6-qa`. No Owner database or model file was modified; untracked `1.ipynb` and `run.md` were left untouched.

Environment (T6 review-fix gates, 2027-01-01): Linux Ubuntu 26.04 with isolated user-space/temporary toolchains — rustc/cargo 1.101.0, Node 24.24.0, npm 11.21.3, Clang 21 resource files and extracted GTK/WebKitGTK dev packages. The R01/R02 gates in section 8 were executed on `746b504`; the R03 gates in section 9 were executed on final tree `1cfc1f8`; section 6 retains the historical `988f4f0` gate record. Native Windows/WebView2 recheck of the two screens was **NOT RUN** in this Linux environment; see sections 8 and 9.

Evidence roots:

- Native/QA logs: `D:\DevTools\Logs\M5-t6-*` (including `M5-t6-native-steps.jsonl`, native screenshots, and gate logs).
- Committed native evidence: [evidence/](evidence/) (`t6-main-db-evidence.txt`, `t6-localization-evidence.json`, `t6-optional-phrasing-live-evidence.json`, and selected screenshots).
- QA databases (not committed): `D:\DevTools\Temp\M5-t6-qa\tutor.sqlite3` (offline walkthrough), `localization.sqlite3` (final-tree vi/en verification), `phrasing.sqlite3` (live optional phrasing).

## 1. Acceptance criteria

| ID | Status | Command / steps | Actual result |
| --- | --- | --- | --- |
| M5-AC1 (T1) | PASS | Prior T1 evidence in [t1-handoff.md](t1-handoff.md) and reviews; current `cargo test --locked -p tutor-core --test tutor_content` | 15 content tests pass on `988f4f0`, including 24 reviewed items / 12 skills, four preserved Practice IDs, target/domain checks, grading, selection/rotation and summary privacy. New localization assertions verify all 24 items have non-empty Vietnamese title/prompt/hints/worked-example steps, distinct hints, preserved formula answers and canonical English summaries. |
| M5-AC2 (T2) | PASS | Prior T2 evidence in [t2-handoff.md](t2-handoff.md); current `cargo test --locked --workspace` plus native restart/resume | 19 `tutor_session` tests pass, covering atomic attempt/mastery/event/session writes, Unverified no-mastery, hints, BKT, stale/duplicate submissions, content-version mismatch/restart, persisted phases and rollback. Native closed-window restart resumed committed Reteach snapshots twice (`tutor.sqlite3`: Inconclusive phase revision 4 and Gap phase revision 24). |
| M5-AC3 (T3) | PASS | Prior T3 evidence in [t3-handoff.md](t3-handoff.md); determinism tests plus native Gap/Inconclusive run | Deterministic tests cover Gap, NoHypotheses, BudgetExhausted, sixth-probe Gap, Unverified probes, rotation and one event per eligible submission. Native offline run produced both Inconclusive `NoHypotheses` Reteach for algebraic manipulation (attempts #1-#3) and Gap Reteach for power-rule after E4 hypotheses and two incorrect probes (#20-#22), including probe rotation `power-cube` -> `direct-square`. |
| M5-AC4 (T4) | PASS | Prior T4 evidence in [t4-handoff.md](t4-handoff.md); `cargo test --locked -p tutor-core --test tutor_hints`; native default-off and enabled local Ollama run | 20 hint tests pass on `988f4f0` (disabled zero-call, timeout/retry bounds, malformed/unsafe fallback, stale response, answer-disclosure rejection, localized prepared fallback). Native default-off walkthrough used prepared hints with Ollama stopped. Native enabled run with local `qwen3.5:4b` made a loopback `/api/chat` request (HTTP 200, ~13 s) and displayed the prepared authored fallback; accepted live phrasing was not observed. No cloud call was made. |
| M5-AC5 (T5) | PASS | Prior T5 fixes and review in [t5-handoff.md](t5-handoff.md), [review-t5.md](review-t5.md); current `npm test`, `npm run build`, native localization run | 117 frontend tests pass in 10 files, including R01-R03 scope/math/phrasing regressions, bilingual shell/error guidance, Riptide palette/gradient tests, sidebar collapse/mobile CSS, Vietnamese/English authored-content, Reteach and language-switch tests, T6 review-fix Practice localization and Tutor draft-retention regressions, and R03 pending mutation/language race regressions. Tauri boundary tests pass (19 desktop tests including localized projection, localized Practice catalog/canonical attempt assertion, preserved legacy behavior and gated phrasing ordering). |
| M5-AC6 (T6) | PASS | Native offline walkthrough at `9ad7e03`; final-tree native vi/en localization verification at `988f4f0`; full gates below; this report, [t6-handoff.md](t6-handoff.md) and [walkthrough.md](walkthrough.md) | Real Tauri/WebView2 native app ran with Ollama stopped at `9ad7e03` against fresh `tutor.sqlite3` and covered start/resume, preview/confirm, real scalar Unverified + rewrite, both prepared hints, third-incorrect diagnosis, Inconclusive Reteach, Gap Reteach, probe rotation, next items and two mid-session restarts. Final tree `988f4f0` was verified natively in Vietnamese and English for authored item title/prompt/concept, prepared hints and Reteach worked example, with canonical attempt JSON preserved. Full workspace gates pass. Historical native evidence predates the R01/R02 fixes; native recheck is tracked under M5-AC7. |
| M5-AC7 (T6 review fixes R01/R02) | PASS for regression tests and gates; native Windows recheck `NOT RUN` | [review-t6.md](review-t6.md); `cargo test --locked --workspace`, `npm test`, all workspace gates on `746b504`; section 8 below | R01: all 4 Practice exercises return localized Vietnamese/English concept/title/prompt; title/prompt render KaTeX/MathML; switching language preserves exercise/draft/preview/confirmation; grading and stored `attempts.exercise` remain canonical English; invalid language returns `INVALID_INPUT`. R02: Tutor draft, preview and confirmation survive English -> Vietnamese -> English on the same session/revision/item; a reload returning a new item does not inherit old answers. Historical `746b504` gates exited 0 with 210 Rust and 112 frontend tests; final tree R03 gates are in section 9. Native Windows/WebView2 recheck of both screens remains required before sign-off. |
| M5-AC8 (T6 re-review fix R03) | PASS for regression tests and gates; native Windows recheck `NOT RUN` | [review-t6.md](review-t6.md) M5-T6-R03; failing tests before fix [evidence/t6-r03-failing-tests.txt](evidence/t6-r03-failing-tests.txt); final gates [evidence/t6-r03-gates.txt](evidence/t6-r03-gates.txt); section 9 below | Deferred submit/refresh tests cover both response orders: Vietnamese content stays, retry draft is restored/editable, attempt feedback is shown and no stale confirmation remains. A stale older refresh after a newer commit reloads the newer revision; stale restart/continue responses do not overwrite the latest language; new-item clearing test remains green. Gated fake `LlmClient` test confirms commit-before-await and current-language resume visibility. Final gates on `1cfc1f8` exit 0 with 211 Rust and 117 frontend tests. Native Windows/WebView2 recheck remains required. |

## 2. T6 native offline walkthrough (commit `9ad7e03`)

Method: `npm run tauri -- dev` launched the real Windows Tauri/WebView2 application against `TUTOR_DB_PATH=D:\DevTools\Temp\M5-t6-qa\tutor.sqlite3` and a fresh WebView2 profile. Ollama was stopped before the run (`D:\DevTools\Logs\M5-t6-ollama-stop.txt`: no `ollama`/`ollama app` process, HTTP `127.0.0.1:11434` unavailable). The real WebView2 page was driven/observed through its native DevTools port; screenshots are WebView2 page captures of the native window (logged under `D:\DevTools\Logs\M5-t6-native-*.png`, selected copies in [evidence/](evidence/)).

1. **Start and diagnostics.** Fresh app launched on the default Vietnamese Chat/Riptide shell (`t6-01-chat-default-vi.png`); language switch to English persisted. Connection check showed local SQLite schema 3, WAL, FTS5 available, and `OLLAMA_UNAVAILABLE` with Ollama stopped (`t6-02-ollama-stopped.png`). Tutor started at revision 1, content version 1, item `algebra-expand-square` for algebraic manipulation; Ollama was not called.
2. **Incorrect hints and Inconclusive Reteach.** Three incorrect answers `x^2 + 2*x + 4`, `x^2 + 2*x + 4`, `x^2 + 4*x + 3` produced attempts #1-#3; hint level 1 showed the prepared guiding question, hint level 2 showed the prepared rule reminder, and the third incorrect entered Diagnosis with empty hypotheses and transitioned to Inconclusive `NoHypotheses` Reteach for algebraic manipulation (revision 4, uncertainty stated, worked example rendered with 5 KaTeX and 5 MathML nodes; `t6-03-inconclusive-reteach.png`). Note: attempt #1 was an `Incorrect` verdict, not Unverified; the earlier mislabeled filename was renamed before evidence archival.
3. **Restart mid-Reteach.** Closed the native window through the titlebar control and relaunched against the same DB. Tutor resumed the committed Reteach at revision 4 with the same concept, uncertainty and worked example (`t6-04-reteach-restored-after-restart.png`). Continue selected the next item `algebra-factor-difference` (revision 5).
4. **Natural progression, real Unverified rewrite, and next items.** Verified attempts #4-#6 mastered algebraic manipulation. On the scalar item `composition-evaluate-at-point`, submitting variable-bearing `x` passed preview/confirm and returned a real `Unverified` verdict with `field=answer`, message requiring a numeric expression without variables, `aria-invalid=true`, draft retained, no mastery event (`t6-05-unverified-scalar-field-error.png`). Rewriting to `19` verified attempt #8 and progressed. Subsequent correct attempts progressed through limits/continuity, derivative definition, exponential/logarithmic and power-rule items; verified attempts rotated items and selected next items as expected.
5. **Gap path and probe rotation.** On power-rule item `direct-square`, three incorrect `x` answers (attempts #18-#20) matched E4 and entered Diagnosis with `hypotheses=[{"errorId":"E4","conceptId":"power-rule"}]` and active probe `power-cube`. Probe 1 was `power-cube` (answered Incorrect, attempt #21); probe 2 rotated to `direct-square` (answered Incorrect, attempt #22), producing Gap Reteach for power-rule with `reteachDecision={"conceptId":"power-rule","uncertainty":null}` (`t6-06-gap-reteach.png`).
6. **Restart mid-Gap-Reteach and recovery.** Closed/relaunched the native app; Resume restored the committed power-rule Gap Reteach at revision 24 with probe history preserved (`t6-07-gap-restored-after-restart.png`). Continue selected the next power-rule item `power-cube` (revision 25); a previewed/confirmed `3*x^2` attempt #23 verified (`VALID` 20 points) and selected trigonometric-derivatives item `trig-sine-derivative` (revision 26).
7. **Final SQLite evidence.** `PRAGMA integrity_check=ok`, `user_version=3`, `journal_mode=wal`; counts: 1 session, 23 attempts (14 Verified, 8 Incorrect, 1 Unverified), 6 mastery rows, 22 mastery_events; session state `present`, item `trig-sine-derivative`, revision 26, content_version 1. Unverified attempt #7 has no mastery event; every scored attempt has one event. Full rows are archived in [evidence/t6-main-db-evidence.txt](evidence/t6-main-db-evidence.txt); canonical `attempts.exercise` JSON never contained grading targets, hints or worked examples.
8. **Payload privacy.** Real WebView2 Tauri invoke audit (`M5-t6-native-payload-audit.json`) on the final Present snapshot returned only `sessionId, revision, contentVersion, phase, conceptId, item, hintLevel, wrongCount, probeCount, activeProbe, hint, reteach`; item keys only `id, conceptId, conceptName, title, prompt, answerFields`; no `target`, `grading`, `errorTemplates`, `hints`, `workedExample` or future hint/worked content. Preview returned only `itemId` and safe normalized/display fields. Rust/Tauri boundary tests also assert future hints and unauthorized worked examples are absent before reveal.

## 3. Final-tree localization verification (commit `988f4f0`)

Fresh QA database `localization.sqlite3` with a fresh WebView profile (default Vietnamese) and Ollama stopped:

1. Default Vietnamese Tutor rendered `Khai triển bình phương của một tổng` (title), Vietnamese concept `Biến đổi đại số`, Vietnamese prompt `Rút gọn (x + 2)^2.` with KaTeX/MathML, and translated controls (`t6-08-vietnamese-item.png`). The English title/prompt did not appear.
2. First and second incorrect answers displayed localized prepared hints in Vietnamese (guiding question and rule reminder; `t6-09-vietnamese-hint.png`), each with KaTeX/MathML; third incorrect displayed the Vietnamese worked example title, steps and labels (`t6-10-vietnamese-reteach.png`). The three attempts persisted canonical English `attempts.exercise` JSON identical in shape/content to the original English summary (no Vietnamese title/prompt stored); session persisted `reteach` revision 4, content version 1.
3. Switching the existing Language control to English reloaded the authorized Reteach payload in English (`Reteach: Algebraic manipulation`, English worked example title/steps; `t6-11-english-reteach-after-switch.png`). Continue selected the English next item `Simplify a difference of squares quotient`.
4. Switching back to Vietnamese reloaded the next item in Vietnamese (`Rút gọn thương của hiệu hai bình phương`, Vietnamese prompt/concept; `t6-12-vietnamese-next-item.png`). Native payload audit on the Present snapshot in Vietnamese showed no hidden keys, no hint/reteach payload, only the current item's canonical shape with localized title/prompt. Final DB: 1 session, 3 attempts, 1 mastery row, 3 events, state present, item `algebra-factor-difference`, revision 5, content_version 1.

Catalog integrity check (independent UTF-8/raw verification): `content/tutor.json` contains 24 English items and 24 Vietnamese `vi` objects plus 12 Vietnamese concept names (252 localized strings); no U+FFFD replacement characters and no accidental `?` inside words; representative escaped samples are `Khai tri\u1ec3n b\xecnh ph\u01b0\u01a1ng c\u1ee7a m\u1ed9t t\u1ed5ng` and `Quy t\u1eafc l\u0169y th\u1eeba`. All original English item fields, IDs, prompts, hints, worked-example answers and grading/formulas are byte-for-byte equal after JSON normalization; only `vi` and `conceptNames.vi` were added. Evidence: [evidence/t6-localization-evidence.json](evidence/t6-localization-evidence.json).

### Content-version decision and compatibility

`SUPPORTED_TUTOR_CATALOG_VERSION` / `content/tutor.json` version remains **1**. The catalog version is the schema/session compatibility marker for grading, selection and state semantics; Vietnamese copy is additive display metadata validated alongside the English content and does not change item IDs, grading, targets, formulas, session state or persisted attempt shape. Compatibility impact: existing content-version-1 sessions (including the offline QA DB and any pre-fix T5 session) remain compatible and resume without migration or forced restart. Existing mismatch/restart tests (`content_mismatch_requires_explicit_restart_preserving_learning_history`, Tauri `tutor_restart_recovers_legacy_v2_reteach_and_content_mismatch`) remain unchanged and pass; no database schema migration was added. If a future change alters grading/selection/item semantics, the catalog version must be bumped and the existing mismatch/restart path exercised again.

Localization architecture: `content/tutor.json` stays core-only (bundled into `tutor-core`, not imported by production frontend sources). Core `TutorItem::summary()`/attempt persistence remains canonical English; `localize_tutor_snapshot` projects only the active safe item summary, an already-revealed prepared hint, or an already-authorized Reteach payload into Vietnamese. Tauri tutor commands accept optional `language` (`"en"` default when omitted, `"vi"` supported) and reject other values with `INVALID_INPUT`; frontend `src/api.ts` passes the existing `Language` state, and `TutorView` reloads the snapshot when that state changes. No language was threaded through grading, persistence or optional-LLM validation. `src/authoredMath.ts` now treats Unicode letters/marks as word boundaries so Vietnamese words such as `một`/`hàm` are not split into accidental single-letter KaTeX variables.

## 4. Optional local Ollama phrasing live validation

After the offline run, local Ollama was restarted (`D:\DevTools\Logs\M5-t6-ollama-restart.txt`; installed `qwen3.5:4b` confirmed via `/api/tags`) and a fresh QA DB `phrasing.sqlite3` was used with English UI. The phrasing checkbox was default off and was enabled through the UI. Submitting incorrect `x^2 + 2*x + 4` committed attempt #1 (Incorrect), invoked local loopback Ollama (`POST /api/chat` at `127.0.0.1:11434` returned HTTP 200 after ~13 s; server log also recorded the model load), and displayed `Prepared offline hint` because strict T4 phrasing validation rejected the model output and safely fell back to the authored hint. The UI retained the draft, showed the feedback `Saved attempt #1`/`Incorrect`, and the session persisted hint level 1, wrong count 1, revision 2. A second live attempt committed attempt #2, hint level 2, revision 3, again with prepared fallback. No cloud call occurred; the fixed adapter is loopback-only and rejects redirects/proxies. Accepted live Ollama phrasing was **not observed** in these runs (recorded as a limitation, not a failure). Evidence: [evidence/t6-optional-phrasing-live-evidence.json](evidence/t6-optional-phrasing-live-evidence.json) and `t6-13-optional-phrasing-fallback.png`.

## 5. Mandatory failure-path matrix

| ID | Status | Evidence |
| --- | --- | --- |
| M5-FP-01 | PASS | `tutor_content` validation tests (malformed JSON, version, IDs, unknown concept, missing coverage, duplicate prompt) plus new invalid-localization tests; built-in catalog fails closed. |
| M5-FP-02 | PASS | `tutor_content` invalid hints/worked-example tests for English and Vietnamese metadata. |
| M5-FP-03 | PASS | `tutor_content` grading validation tests (functions, grammar, variables, intervals/domains, targets). |
| M5-FP-04 | PASS | `tutor_content` hand-verified correct/wrong answers, scalar variable rejection, expression/derivative checks. |
| M5-FP-05 | PASS | `limit-*` scalar target grading tests use authored constants on declared safe domains; no singularity sampling. |
| M5-FP-06 | PASS | `tutor_selection` fresh/tie/all-mastered/missing/rotation tests. |
| M5-FP-07 | PASS | `tutor_selection` rotation tests plus native alternating items and probe rotation (`power-cube` -> `direct-square`). |
| M5-FP-08 | PASS | Tauri boundary/unit tests, native payload audit and localized projection tests confirm hidden targets/grading/future hints/worked examples are absent; Practice UI payload exposes only safe localized display fields and omits `vi` metadata and `errorTemplates` (R01 test). |
| M5-FP-09 | PASS | `tutor_session` 19 tests cover transitions, revisions, stale/duplicate rejection, rollback, restart and content mismatch; native restarts resumed Inconclusive and Gap Reteach snapshots. |
| M5-FP-10 | PASS | `tutor_session` Gap/NoHypotheses/BudgetExhausted/sixth-probe/Unverified-probe/one-event tests; native Inconclusive and Gap flows, probe rotation and event counts. |
| M5-FP-11 | PASS | `tutor_hints` 20 tests cover disabled zero calls, timeout/malformed/unsafe/stale fallback, retry ceiling and localized fallback; live local Ollama fallback recorded. |
| M5-FP-12 | PASS | Tauri/desktop 19 tests; frontend 117 tests cover field errors, focus, keyboard, narrow CSS, stale confirmation, preserved Practice, Practice localization with drafts, Tutor draft retention across language switches and R03 pending mutation/refresh race coordination; native vi/en Tutor verification completed (historical pre-R01/R02/R03, native recheck of both screens `NOT RUN` on the Linux gate host). |

## 6. Workspace quality gates (commit `988f4f0`)

Run before committing/pushing the product code change; logs:

- `D:\DevTools\Logs\M5-t6-localization-frontend-gates.txt`
- `D:\DevTools\Logs\M5-t6-localization-rust-gates.txt`

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 206 Rust tests passed, 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm test -- --run                                                 exit 0, 108 frontend tests passed in 10 files
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
```

Rust test breakdown: 17 desktop unit/boundary tests (including new localization/attempt-canonicalization test), 39 tutor-core unit tests, and integration suites: diagnosis 8, error classification 8, LLM mock 21, M4 evaluation 5, math checker 7, math decomposition 9, math normalization 8, math review regressions 2, practice catalog 9, practice core 5, practice mastery 6, tutor content 15, tutor hints 20, tutor preview 3, tutor selection 5, tutor session 19 (total 206).

## 7. Defects and limitations

- **Open defects:** none found in the T6 QA run. No case accepted a wrong math answer.
- Native verification was performed on Windows 11/WebView2 only; other platforms are `NOT RUN`.
- Optional local Ollama phrasing was live-tested for safe fallback only; accepted live phrasing (`source=ollama`) was **not observed**. Deterministic fake-client tests cover accepted-bounded phrasing, retry ceiling and fallback; T4 live acceptance rates remain unmeasured.
- Vietnamese optional phrasing with the existing ASCII-only T4 validator is covered by a deterministic fallback test; live accepted Vietnamese phrasing was not tested.
- Vietnamese localization covers Tutor learner-facing authored item/concept/hint/Reteach copy and Practice concept/title/prompt copy (R01).
- Native Windows/WebView2 recheck of the R01 Practice screen, R02 Tutor language switching and R03 pending submission/language race behavior after the regression tests and gates is **NOT RUN** in the 2027-01-01 Linux gate session; it remains required before Owner/Tech Lead sign-off.
- BKT parameters and mastery thresholds remain uncalibrated; numerical `Verified` means seeded-sample agreement, not a symbolic proof; no learner-improvement claim is made.
- Riptide palette/gradients follow the Owner's written direction/token addendum; pixel-level matching to a separate reference image is not claimed. Chat/conversation and M6 document RAG remain out of M5 scope.
- This QA report is not independent approval. Codex independent review and Owner/Tech Lead sign-off remain required; M5 remains under review and is not marked `DONE`.

## 8. T6 review-fix verification (R01/R02, 2027-01-01)

Reviewed findings: [review-t6.md](review-t6.md). Fixes committed on `main`: `3bbf28e` (`feat(ui): localize practice exercises and render authored math`) and `746b504` (`fix(ui): preserve tutor drafts across language changes`).

| Finding | Status | Commands / steps | Actual result |
| --- | --- | --- | --- |
| M5-T6-R01 | PASS (regression tests/gates); native Windows recheck `NOT RUN` | `cargo test --locked --workspace`; `cargo test --locked -p tutor-core --test practice_catalog`; `cargo test --locked -p ai-math-tutor-desktop`; `npm test`; gate log [evidence/t6-r01-r02-gates.txt](evidence/t6-r01-r02-gates.txt) | Rust: `practice_catalog` 12 passed (all 12 concepts and 4 exercises have non-empty `vi` metadata; malformed/missing/empty localization rejected; version-2 catalog rejected; localized projection separate from canonical English serialization). Desktop/Tauri: 18 passed, including `practice_catalog_localizes_all_exercises_and_persists_canonical_attempts` — `None`/`"en"` and `"vi"` return 4 exercises; ids/concepts/functions/intervals/seeds/allowed functions preserved; localized concept/title/prompt match reviewed metadata; UI payload omits `errorTemplates` and `vi`; `"fr"` returns `INVALID_INPUT`; submitted `direct-square` answer `2x` is Verified and stored `attempts.exercise` equals canonical English catalog JSON with no Vietnamese metadata. Frontend `PracticeView.test.tsx`: all 4 exercises verified in Vietnamese and English with KaTeX and MathML in localized prompts and localized concept/title checks; language switch with draft `2x`, preview and confirmation preserves selected exercise, draft, preview and confirmation in both directions. |
| M5-T6-R02 | PASS (regression tests/gates); native Windows recheck `NOT RUN` | `npm test`; gate log [evidence/t6-r01-r02-gates.txt](evidence/t6-r01-r02-gates.txt) | `TutorView.test.tsx` regression `preserves the Tutor draft, preview and confirmation across language switches in both directions` passes: English draft `x^2 + 4*x + 4` + preview + confirm survives EN -> VI -> EN with same snapshot/revision/item and `start_or_resume_tutor` called with `{language:"en"}`, `{language:"vi"}`, `{language:"en"}`. Regression `does not carry a Tutor draft onto a new item returned after a language switch` passes: VI reload returning revision 2 item `algebra-factor-difference` renders an empty Answer field, so the old draft is cleared. Full frontend suite: 112 passed in 10 files. |

Review-fix files: `content/derivatives.json` (version 3 + required `vi` metadata), `crates/tutor-core/src/language.rs` (shared `DisplayLanguage`, re-exported as `TutorLanguage`), `crates/tutor-core/src/{lib,practice,tutor}.rs`, `crates/tutor-core/tests/practice_catalog.rs`, `src-tauri/src/commands.rs`, `src/api.ts`, `src/components/{PracticeView,TutorView}.tsx`, `src/components/{PracticeView,TutorView}.test.tsx`, `src/App.test.tsx`.

Catalog-version decision for Practice: `content/derivatives.json` and `SUPPORTED_CATALOG_VERSION` moved from **2 to 3** because every concept and exercise now requires validated Vietnamese display metadata; a version-2 catalog is rejected as `UnsupportedVersion(2)`. English fields, IDs, functions, intervals, seeds, allowed functions and grading definitions are byte-equivalent to the previous catalog. Stored Practice attempts persist their canonical exercise snapshot and do not depend on the catalog version, so no SQLite migration or attempt rewrite was required. The Tutor catalog version remains **1** as recorded in section 3.

Workspace quality gates on the exact review-fix tree `746b504` (all exit 0; recorded in [evidence/t6-r01-r02-gates.txt](evidence/t6-r01-r02-gates.txt)):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 210 Rust tests passed, 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm test                                                          exit 0, 112 frontend tests passed in 10 files
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
```

Rust test breakdown (210): 18 desktop, 39 tutor-core unit, diagnosis 8, error classification 8, LLM mock 21, M4 evaluation 5, math checker 7, math decomposition 9, math normalization 8, math review regressions 2, practice catalog 12, practice core 5, practice mastery 6, tutor content 15, tutor hints 20, tutor preview 3, tutor selection 5, tutor session 19.

Native recheck scope: `review-t6.md` asked to recheck both screens natively after regression tests and gates. The gate host for this follow-up was Linux Ubuntu 26.04 without the Windows/WebView2 desktop host, so that native recheck is explicitly `NOT RUN`; regression tests and all workspace gates above are the executed evidence. Owner/Codex must perform the native Windows/WebView2 recheck before M5 sign-off.

## 9. T6 re-review fix verification (R03, 2027-01-01)

Finding: [review-t6.md](review-t6.md) `M5-T6-R03` (major) — a pending submission can overwrite the selected language and lose the answer. Product fix commit: `1cfc1f8` (`fix(ui): keep latest tutor language during pending mutations`). Handoff: [t6-r03-handoff.md](t6-r03-handoff.md).

### Fail-before-fix reproduction

Command against pre-fix product tree `746b504` with the new R03 tests: `npm test -- src/components/TutorView.test.tsx`. Result: **3 failed | 22 passed (25)**:

- `keeps the latest language, draft and feedback when a pending submit resolves after the language refresh` — `AssertionError: expected 'Expand a binomial square' to be 'Khai triển bình phương của một tổng'` (pending English submission overwrote Vietnamese and the draft had been cleared).
- `keeps the latest language when a stale restart response resolves after the language refresh` — English restarted snapshot overwrote the Vietnamese refresh.
- `keeps the latest language when a stale continue response resolves after the language refresh` — English continued snapshot overwrote the Vietnamese next item.

Exact excerpt archived in [evidence/t6-r03-failing-tests.txt](evidence/t6-r03-failing-tests.txt). The submit-before-refresh response-order test already passed on the old code; both response orders plus stale older refresh, restart and continue were kept/added as regression tests.

### Fix verification

| Check | Status | Evidence |
| --- | --- | --- |
| Pending submit + refresh-first order | PASS | `keeps the latest language, draft and feedback when a pending submit resolves after the language refresh`: Vietnamese title/hint remains, Answer field contains editable `x^2 + 2*x + 4`, attempt #1 feedback shows in Vietnamese, confirmation is cleared, Check answer disabled. |
| Pending submit + submit-first order | PASS | `keeps the latest language, draft and feedback when a pending submit resolves before the language refresh`: same final assertions after resolving submit before the Vietnamese refresh response. |
| Older refresh after newer commit | PASS | `ignores an older language refresh that resolves after a newer committed submission`: refresh returning older revision is rejected, a second Vietnamese refresh at committed revision 2 is fetched, draft/feedback/hint remain. |
| Stale restart response | PASS | `keeps the latest language when a stale restart response resolves after the language refresh`: stale English restart response cannot overwrite Vietnamese restarted session; field stays empty. |
| Stale continue response | PASS | `keeps the latest language when a stale continue response resolves after the language refresh`: Vietnamese continuation item persists, English stale response ignored, draft remains cleared. |
| New-item clearing retained | PASS | Existing `does not carry a Tutor draft onto a new item returned after a language switch` still passes in the 117-test frontend suite. |
| Backend commit-before-await with fake client | PASS | New Rust desktop test `tutor_phrasing_commits_before_awaiting_model_and_language_refresh_sees_committed_revision`: gated fake `LlmClient` blocks phrasing after commit; a concurrent resume sees revision 2, wrong count 1, hint level 1 and prepared hint; Vietnamese projection yields Vietnamese title/hint; after release the submission returns revision 2 and English/VI projections localize correctly. Fake called once, one attempt stored. |

Fix summary: `TutorView` now tracks snapshot language, load sequence and pending language loads. Submit/restart/continue capture request language; when the current language differs on resolution, the newer semantic snapshot position is recorded and reconciled against the latest language (reusing a current-language snapshot at that position, waiting for a pending current-language load, or starting one). A submit that keeps the retry draft restores the submitted answer values after a language refresh; stale refresh responses with older session id or revision are ignored and refetched. Backend contracts, grading, storage and optional phrasing behavior are unchanged.

Workspace gates on exact final tree `1cfc1f8` (all exit 0; evidence [evidence/t6-r03-gates.txt](evidence/t6-r03-gates.txt)):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 211 Rust tests passed, 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm test                                                          exit 0, 117 frontend tests passed in 10 files
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
```

Rust breakdown (211): 19 desktop, 39 tutor-core unit, diagnosis 8, error classification 8, LLM mock 21, M4 evaluation 5, math checker 7, math decomposition 9, math normalization 8, math review regressions 2, practice catalog 12, practice core 5, practice mastery 6, tutor content 15, tutor hints 20, tutor preview 3, tutor selection 5, tutor session 19.

Native Windows/WebView2 recheck of R03 race behavior remains **NOT RUN** on the Linux gate host; Owner/Codex must perform it before sign-off.
