# M4 T4 independent review

Date: 2026-12-20.
Reviewer: Codex, Architect and Reviewer.
Reviewed commit: `2d1a28f4b4f10e3ca1bc6dba988723dfb47c894e`.
Base: `a5e222e` (Owner-approved T4 diagnosis contract).
Branch: `feat/m4-learner-model`.
Verdict: approved; no open blocker or major finding for T4.

## Standards

No hard violation found. Diagnosis is a deterministic pure function in `tutor-core`,
operates on the validated catalog graph, uses explicit mastery/history inputs, and adds
no database, UI or external dependency.

## Spec

T4 matches the approved stepwise diagnosis contract:

- Empty hypotheses return `Inconclusive(NoHypotheses)` without selecting a probe.
- Hypotheses are sorted by T3 `(error_id, concept_id)` order; the first branch keeps
  priority until a gap is found or the six-probe budget is exhausted.
- Incorrect outcomes count cumulatively by concept; Correct does not reset them;
  Unverified adds no correctness evidence but consumes budget.
- Every Gap requires two Incorrect probe records. It is returned only if each direct
  prerequisite has mastery `>= 0.95`; otherwise the lowest-mastery unmet prerequisite
  is selected, with concept-ID tie breaking and missing mastery set to `0.3`.
- Recursive prerequisite descent, BKT-updated mastery across calls, full ordered history,
  and exact sixth-probe Gap/Inconclusive boundaries are covered by deterministic tests.
- The function returns concept IDs, not question content; this follows the approved
  scope and leaves real probe content to M5 or a separately approved content task.

No missing or out-of-scope behavior was found in the reviewed T4 diff.

## Verification

- `git diff --check a5e222e..2d1a28f4b4f10e3ca1bc6dba988723dfb47c894e` — passed.
- `cargo test --locked -p tutor-core --test diagnosis` — passed, 8 tests.
- `cargo test --locked -p tutor-core --test error_classification` — passed, 8 tests.
- `cargo test --locked -p tutor-core --test practice_mastery` — passed, 6 tests.
- `cargo fmt --all -- --check` — passed.
- DeepSeek's remaining workspace gates are recorded in `docs/modules/M4/t4-handoff.md`; this review independently reran focused Rust tests and formatting, not the complete workspace gate set.

## Next step

T4 is approved. DeepSeek may complete T5: run exactly twenty deterministic synthetic
scenarios through the stepwise API and prerequisite-only baseline, apply T2 BKT between
calls, report per-case and aggregate evidence without improvement claims, and complete
the M4 QA report and English walkthrough. M4 remains in BUILD and is not DONE.
