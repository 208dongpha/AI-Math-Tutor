# M5 T5 independent review

Codex reviewed through 6b1b496. All six workspace checks and 83 frontend tests passed locally. Static findings require changes before T6. Native walkthrough remains pending.

## M5-T5-R01 — major, previous probe feedback

In TutorView.tsx submit a probe that returns Unverified and advances to a different item with the same answer field. The handler clears the draft but copies the old field error. feedbackField marks the new input invalid and the UI claims the draft remains. The sixth probe can even show edit instructions during Reteach. Incorrect stage feedback has the same targeting risk.

Scope field errors, focus and retry copy to an unchanged exercise. On progression announce the previous outcome separately and identify the new step. Cover a rotated probe, terminal Reteach and same-item retry.

## M5-T5-R02 — major, math typography

Open algebra-expand-square and inspect the prompt and worked example. MathText requires explicit delimiters, but raw content such as (x + 2)^2 and x^2 + 10*x + 25 arrives without them. Only the preview supplies delimiters. Render authored math consistently across prompts, hints, example steps and answers, including fractions and primes. Preserve grading and T4 validation inputs. Use valid block containers around MathText. Assert actual KaTeX and MathML with representative real catalog content.

## M5-T5-R03 — major, optional phrasing unreachable

In commands.rs submit_tutor_answer_task calls the prepared-only core path. App.tsx passes no model or hint preference to TutorView. Even with a model installed the T4 optional path is unreachable. Expose opt-in local phrasing using the selected supported model, default off. Retain zero-call offline behavior, safe fallback, revision guards and exactly one submission. Cover both modes using deterministic clients. Leave live validation to T6.
