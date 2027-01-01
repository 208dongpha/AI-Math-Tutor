# M5 T6 handoff: native Windows/WebView2 walkthrough, bilingual Tutor content localization and final QA

Date: 2026-12-30.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `main` (main-only policy; no topic branch created).
Product code commit: `988f4f0` (`feat(tutor): localize Vietnamese authored tutor content`).
Base before the T6 localization fix: `9ad7e03` (`docs(repo): adopt main-only workflow and update status`).
Preceding M5 integration/base commits: `91ac25a` and the T1-T5 history recorded in prior handoffs.
Status: T6 native walkthrough, final QA evidence, reports and walkthrough are delivered for Codex independent review and Owner/Tech Lead sign-off. M5 remains **not DONE** and was not approved by QA.

Review follow-up (2027-01-01): Codex review findings `M5-T6-R01` and `M5-T6-R02` are resolved in product commits `3bbf28e` and `746b504`; see [t6-review-fixes-handoff.md](t6-review-fixes-handoff.md). Re-review finding `M5-T6-R03` (pending Tutor mutation and language race) is resolved in `1cfc1f8`; see [t6-r03-handoff.md](t6-r03-handoff.md). The native evidence below remains historical at `988f4f0`; native Windows/WebView2 recheck of the fixed screens is still required.

## Scope completed

### T6 native Windows/WebView2 offline walkthrough

Using `npm run tauri -- dev` against a fresh QA database at `D:\DevTools\Temp\M5-t6-qa\tutor.sqlite3` and a fresh WebView2 profile, with Ollama stopped and verified unreachable at `127.0.0.1:11434`:

- Verified default Vietnamese Chat/Riptide startup, English language switch, local SQLite schema 3 / WAL / FTS5 diagnostics, and `OLLAMA_UNAVAILABLE` connection state.
- Completed start/resume, preview/confirm gating, both prepared hints (`Guided question` then `Rule reminder`), third-incorrect diagnosis with no hypotheses -> Inconclusive `Reteach` worked example, and Continue -> next item.
- Restarted the app mid-Reteach (native titlebar close + relaunch) and confirmed resume of the committed Inconclusive Reteach at revision 4, then Continue selected `algebra-factor-difference`.
- Progressed naturally through topics to power-rule, including a real `Unverified` scalar response on `composition-evaluate-at-point` (`x` with field error, draft retained, `aria-invalid=true`, **no mastery event**) followed by rewrite `19` -> Verified.
- Triggered E4 error hypotheses with three incorrect `x` answers on `direct-square`; Diagnosis probe 1 was `power-cube`, probe 2 rotated to `direct-square`; two incorrect probes produced Gap Reteach for `power-rule` with `reteachDecision={"conceptId":"power-rule","uncertainty":null}`.
- Restarted mid-Gap-Reteach and confirmed resume of the committed Gap decision and probe history at revision 24; Continue selected next item `power-cube`; `3*x^2` verified attempt #23 and selected `trig-sine-derivative`.
- Final QA DB: `integrity_check=ok`, `user_version=3`, `journal_mode=wal`; 1 session, 23 attempts (14 Verified / 8 Incorrect / 1 Unverified), 6 mastery rows, 22 mastery_events; session state `present`, item `trig-sine-derivative`, revision 26, `content_version=1`.
- Evidence: `docs/modules/M5/evidence/t6-main-db-evidence.txt`, selected native screenshots `t6-01` through `t6-07` in `docs/modules/M5/evidence/`, and full native step/screenshot logs under `D:\DevTools\Logs\M5-t6-*`.

### Owner-requested Vietnamese Tutor authored-content localization (`988f4f0`)

The Owner added a direct requirement during T6: when Vietnamese is selected, Tutor exercise title/prompt, prepared hints and Reteach worked-example text/labels must also be Vietnamese. Implemented with the smallest boundary-preserving approach:

- Added reviewed Vietnamese copy to the **core-only** catalog `content/tutor.json`: top-level `conceptNames.vi` for all 12 concepts and per-item `vi` title/prompt/hints/workedExample for all 24 items (252 strings total; formulas/answers unchanged). `content/tutor.json` remains outside production frontend bundles.
- Core `TutorItem::summary()` and persisted `attempts.exercise` stay canonical English; new `localize_tutor_snapshot` projects only the active safe item summary, an already-revealed prepared hint or an already-authorized Reteach payload into Vietnamese. It never adds future hints/worked examples or hidden grading content.
- Tauri tutor commands accept optional `language` (`"en"` default, `"vi"` supported, other values `INVALID_INPUT`). The existing frontend `Language` state is passed through `src/api.ts`; `TutorView` reloads its snapshot when language changes. No language was threaded through grading, persistence or the optional-LLM validation path.
- `src/authoredMath.ts` treats Unicode letters/marks as word boundaries so Vietnamese prose words such as `một`, `hàm`, `của` are not split into accidental single-letter KaTeX variables; KaTeX/MathML rendering remains intact.
- Regression tests added/updated for both locales: 24-item localized catalog validation and malformed VI rejection (Rust), safe localized projection + canonical English attempts + hidden-key checks (Rust), localized phrasing fallback (Rust), Tauri localized task/privacy/invalid-language test, frontend Vietnamese item/hints/Reteach/language-switch tests and authored-math Unicode tests.
- Final-tree native verification used fresh `D:\DevTools\Temp\M5-t6-qa\localization.sqlite3` and a fresh profile: default vi item/prompt/concept and KaTeX/MathML rendered in Vietnamese; vi hints 1/2 and vi Reteach worked example verified; DB `attempts.exercise` remained canonical English for all three vi submissions; switching to English reloaded English Reteach and next item; switching back to Vietnamese reloaded Vietnamese next item; vi Present payload audit contained no hidden keys. Evidence: `docs/modules/M5/evidence/t6-localization-evidence.json`, screenshots `t6-08` through `t6-12`.
- UTF-8 safety: `content/tutor.json` was repaired/verified from a dedicated UTF-8 translation file; independent raw/codepoint checks confirm 0 replacement characters, 0 accidental `?` inside words, and representative escapes `Khai tri\u1ec3n b\xecnh ph\u01b0\u01a1ng c\u1ee7a m\u1ed9t t\u1ed5ng` and `Quy t\u1eafc l\u0169y th\u1eeba`. Original English fields/formulas/IDs are unchanged versus `9ad7e03`.

### Content version decision and compatibility impact

`content/tutor.json` version and `SUPPORTED_TUTOR_CATALOG_VERSION` remain **1**. The catalog version marks schema/session compatibility for grading, selection and state semantics; Vietnamese strings are additive, validated display metadata that do not alter item IDs, grading, targets, formulas, session columns or persisted attempt shape. Existing content-version-1 sessions (including the T6 offline QA DB and pre-fix T5 sessions) remain compatible without migration or forced restart; the existing content-version mismatch/restart tests remain unchanged and pass. A future semantic change to grading/selection/session content must bump the version and exercise the existing mismatch/restart path again.

### Optional local Ollama phrasing live validation

Ollama was restored running and `qwen3.5:4b` confirmed installed locally. A fresh QA DB `phrasing.sqlite3` and English UI were used; the checkbox was default off and toggled on through the UI. Incorrect `x^2 + 2*x + 4` committed attempt #1, invoked local loopback Ollama (`POST /api/chat` HTTP 200 after ~13 s; server log showed model load) and displayed `Prepared offline hint` because strict T4 validation rejected the model response and safely fell back to authored text. Draft retention, feedback, hint level 1, wrong count 1, revision 2 were verified; a second live attempt reached hint level 2/revision 3 with prepared fallback. No cloud call was made (fixed loopback adapter rejects redirects/proxies). Accepted live Ollama phrasing (`source=ollama`) was **not observed** and remains a recorded limitation. Evidence: `docs/modules/M5/evidence/t6-optional-phrasing-live-evidence.json`, screenshot `t6-13-optional-phrasing-fallback.png`. Ollama was left running afterward.

## Verification evidence and gates

Product commit `988f4f0` full workspace gates (all exit 0):

```text
cargo fmt --all -- --check                                        exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings     exit 0
cargo test --locked --workspace                                   exit 0, 206 Rust tests passed, 0 failed
npm run lint                                                      exit 0
npm run typecheck                                                 exit 0
npm test -- --run                                                 exit 0, 108 frontend tests passed in 10 files
npm run build                                                     exit 0 (existing Vite chunk-size advisory only)
```

Logs: `D:\DevTools\Logs\M5-t6-localization-frontend-gates.txt`, `D:\DevTools\Logs\M5-t6-localization-rust-gates.txt`. Earlier T5/frontend evidence remains recorded in [t5-handoff.md](t5-handoff.md).

QA documentation delivered in the docs commit following `988f4f0`:

- [test-report.md](test-report.md) — per-AC and per-failure-path PASS evidence, native walkthrough, SQLite counts, localization/live phrasing results, gates and limitations.
- [walkthrough.md](walkthrough.md) — seven-section English Owner walkthrough with Mermaid diagram, decisions, run/verify steps, limits and interview questions.
- [test-plan.md](test-plan.md), [design.md](design.md), [README.md](../../../README.md), [STATUS.md](../../STATUS.md) — T6 delivered status, localization addendum/content-version decision, setup/status updates.
- [evidence/](evidence/) — selected native screenshots, main DB evidence text, localization evidence JSON and optional-phrasing evidence JSON.

## Changed files (product commit `988f4f0`)

`content/tutor.json`; `crates/tutor-core/src/{lib,session,tutor}.rs`; `crates/tutor-core/tests/{tutor_content,tutor_hints,tutor_session}.rs`; `src-tauri/src/commands.rs`; `src/api.ts`; `src/authoredMath.ts`; `src/authoredMath.test.tsx`; `src/components/TutorView.tsx`; `src/components/TutorView.test.tsx`.

## Limitations and next action

- T6 QA is Developer/QA evidence only; Codex independent review and Owner/Tech Lead sign-off remain required. M5 is not `DONE`; `docs/STATUS.md` sets `Next actor: Codex, Architect and Reviewer` and `State: REVIEW`.
- Optional local Ollama live phrasing produced safe prepared fallback; accepted live phrasing was not observed. Deterministic fake-client tests cover accepted/retry/fallback paths, including localized fallback.
- Vietnamese optional phrasing live acceptance was not tested; the ASCII-oriented T4 validator falls back safely to localized prepared hints in deterministic testing.
- Native verification was Windows 11/WebView2 only. Existing M1/M3 historical screenshots remain untouched; T6 screenshots are new files under `docs/modules/M5/evidence/`.
- BKT remains uncalibrated; numerical verification is not symbolic proof; no learner-improvement claim. Chat/RAG remains local-only M5 shell behavior with M6 retrieval/ingestion not started.
- Untracked Owner files `1.ipynb` and `run.md` were preserved untouched. `main` only; no merge/tag/DONE was performed.
- Next action: Codex independent review of T6 evidence and product commit `988f4f0`; Owner/Tech Lead sign-off after review.
