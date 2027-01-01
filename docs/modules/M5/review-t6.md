# M5 T6 independent review

Codex reviewed product 988f4f0 and evidence cff50ad on main. Return to BUILD before sign-off.

## M5-T6-R01 (major) — Practice still shows English

Select Vietnamese, open Practice and inspect direct-square (Owner screenshot 1). Expect a Vietnamese skill, title and prompt with formatted math. PracticeView.tsx lines 441 and 479–481 display the English catalog directly. listPracticeExercises sends no locale. Cover all four exercises, both languages and switching with a draft. Keep grading and stored snapshots canonical.

## M5-T6-R02 (major) — switching languages discards Tutor input

Type an answer in Tutor and switch languages before submitting. Expect the same draft on the same session, revision and item. TutorView.tsx lines 205–235 reload on language changes and unconditionally clear answers. The switch test checks translated text without entering a draft. Cover both directions and ensure a new item cannot inherit old answers.

## Evidence scope

Static review and QA evidence inspection only. The offline database record shows 23 attempts and 22 events including one unscored Unverified attempt. The full offline run predates localization. The later Tutor localization checks do not cover Practice or draft retention. Live Ollama demonstrated fallback only. Recheck both screens natively after regression tests and gates.

## Independent re-review on 2027-01-01

Reviewed 3bbf28e and 746b504 with QA handoff cd34a7c. Return M5 to BUILD.

- R01 closed in code. The localized Practice projection keeps canonical grading and stored snapshots separate. Tests cover all four exercises, both languages and switching with a confirmed preview.
- R02 closed for switching before submission. The position comparison preserves the draft at the same session, revision, phase and item. The replacement-item test covers clearing it.
- Native Windows/WebView2 recheck of both screens remains NOT RUN on this Linux host. Repeat before Owner sign-off.

### M5-T6-R03 (major) — a pending submission can overwrite the selected language and lose the answer

Found by static review at 746b504. The existing language tests exercise settled requests. The following order is possible without a database failure.

1. In English, enable hint phrasing and submit a first incorrect answer. Delay the hint response. Core saves the new revision before awaiting phrasing in crates/tutor-core/src/hints.rs (submit_tutor_answer_with_hints).
2. Switch to Vietnamese using the enabled sidebar selector in src/App.tsx. Let startOrResumeTutor return the committed revision with the same exercise before the submit promise resolves.
3. Resolve the original English submission. Expect Vietnamese authored content, the editable incorrect answer, feedback for the attempt and no stale confirmation.

In src/components/TutorView.tsx lines 218–245 the newer revision clears answers. Lines 391–449 leave the now-empty answers untouched on an incorrect retry and install the English submission unconditionally. The command localizes using the original language after awaiting the model (src-tauri/src/commands.rs lines 253–263). No further language effect runs.

DeepSeek should first demonstrate the failure with deferred promises and a fake client. Coordinate language refresh with pending mutations so the latest language wins and the normal retry draft policy survives. Cover both response orders, check restart and continue for stale responses, and retain the new-item clearing test. Rerun gates and hand back for independent review.

### Independent checks

On Linux, Codex ran `cargo fmt --all -- --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace` (210 passed, 0 failed), `npm run lint`, `npm run typecheck`, `npm test` (112 passed in 10 files) and `npm run build`. All exited 0. Vite reported the existing chunk-size advisory. These tests do not exercise R03.

## R03 independent re-review on 2027-01-01

Codex reviewed product 1cfc1f8 and QA evidence 4711c3c. R03 closed. No open blocker or major remains for T6.

The pre-fix evidence records three failures where English content replaced Vietnamese. The deferred tests now cover both submission and refresh completion orders, a stale revision requiring another refresh, and delayed restart and continue responses. The gated fake client confirms a refresh can see the committed revision while phrasing is pending, with one attempt recorded. TutorView restores the submitted values for an eligible retry, invalidates confirmation and uses the selected language for the committed position. Session ordering agrees with the latest-session query in session.rs.

Codex independently ran all checks on Linux at 4711c3c. All exited 0.

- `cargo fmt --all -- --check`
- `cargo clippy --locked --workspace --all-targets -- -D warnings`
- `cargo test --locked --workspace` (211 passed, 0 failed)
- `npm run lint`
- `npm run typecheck`
- `npm test` (117 passed in 10 files, 0 failed)
- `npm run build` (existing Vite chunk-size advisory)

Native Windows/WebView2 recheck is NOT RUN on this Linux host. See [module review](review.md) for Owner acceptance.
