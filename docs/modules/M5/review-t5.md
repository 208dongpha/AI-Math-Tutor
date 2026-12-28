# M5 T5 independent review

Initial review through `6b1b496` identified R01-R03 below; they were fixed in `1fe46d4` and `d589e29`. This file preserves those original findings. See the re-review at the end for the current verdict. Native walkthrough remains pending.

## M5-T5-R01 — major, previous probe feedback

In TutorView.tsx submit a probe that returns Unverified and advances to a different item with the same answer field. The handler clears the draft but copies the old field error. feedbackField marks the new input invalid and the UI claims the draft remains. The sixth probe can even show edit instructions during Reteach. Incorrect stage feedback has the same targeting risk.

Scope field errors, focus and retry copy to an unchanged exercise. On progression announce the previous outcome separately and identify the new step. Cover a rotated probe, terminal Reteach and same-item retry.

## M5-T5-R02 — major, math typography

Open algebra-expand-square and inspect the prompt and worked example. MathText requires explicit delimiters, but raw content such as (x + 2)^2 and x^2 + 10*x + 25 arrives without them. Only the preview supplies delimiters. Render authored math consistently across prompts, hints, example steps and answers, including fractions and primes. Preserve grading and T4 validation inputs. Use valid block containers around MathText. Assert actual KaTeX and MathML with representative real catalog content.

## M5-T5-R03 — major, optional phrasing unreachable

In commands.rs submit_tutor_answer_task calls the prepared-only core path. App.tsx passes no model or hint preference to TutorView. Even with a model installed the T4 optional path is unreachable. Expose opt-in local phrasing using the selected supported model, default off. Retain zero-call offline behavior, safe fallback, revision guards and exactly one submission. Cover both modes using deterministic clients. Leave live validation to T6.

## Re-review: bilingual Riptide shell and T5 checkpoint

Date: 2026-12-26. Fixed point: `d589e29`. Reviewed checkpoint: `23cd42f` on the then-current `feat/m5-tutor` branch. Integrated to `main` at `91ac25a` on 2026-12-27.

### Standards

- No hard documented-standard violations or actionable code smells found in the new chat shell, bilingual UI, desktop sidebar collapse, or Riptide styling.
- `1.ipynb` and `run.md` are Owner files and were left untouched.

### Spec and Owner request

- The default Chat view is local-only and clearly says document retrieval and citations are M6 work; it does not make chat backend or upload calls.
- Vietnamese default/English switch, persisted language, persistent desktop icon rail, retained mobile drawer, and shared Riptide tokens across Chat, Tutor, and Practice match the approved T5 scope addendum.
- The palette follows the Riptide direction but is not pixel-matched to every reference swatch; this is recorded in the handoff.
- No code-level mismatch was found. The earlier R01-R03 findings are recorded as resolved in the T5 handoff and checkpoint commits.

### Verification

- Codex ran `npm run lint`, `npm run typecheck`, `npm test -- --run`, and `npm run build`: all exited 0; 105 frontend tests passed in 10 files. The build emitted the existing Vite chunk-size advisory. Log: `D:\DevTools\Logs\Codex-M5-riptide-independent-frontend-review.txt`.
- The T5 handoff records the full Rust gates as passing with 201 tests. Rust source was unchanged in this UI checkpoint, so Codex did not rerun the Rust suite.
- Native smoke preview: launched the Tauri dev app on Windows at 976x649. The default Vietnamese Chat screen and Riptide palette rendered without a blank window. The complete T6 native walkthrough and fresh QA evidence remain pending.

### Verdict

No open blocker or major finding for this checkpoint. T5 UI review is clear to proceed to T6 on `main`. M5 remains `BUILD`, not `DONE`; final sign-off remains with the Owner/Tech Lead.
