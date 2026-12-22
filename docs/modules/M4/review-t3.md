# M4 T3 independent review

Date: 2026-12-20.
Reviewer: Codex, Architect and Reviewer.
Reviewed commit: `64e677a281a2773ec3c37d4c7d55755f90dc80b4`.
Base: `53f793f` (T2 approval recorded).
Branch: `feat/m4-learner-model`.
Verdict: approved; no open blocker or major finding for T3.

## Standards

No hard violation found. Classification and expression comparison remain in `tutor-core`; the comparator reuses the existing M2 seeded sampler, domain threshold, grammar validation and tolerance function. Persistence remains within the existing practice transaction, and no dependency or UI change was added.

## Spec

T3 matches the approved M4 classification rules:

- Only `Incorrect` verdicts can produce hypotheses; Verified and Unverified attempts produce none.
- Direct exercises classify the submitted answer; guided exercises classify the final result.
- Each template is compared numerically under the exercise's variable, function allowlist, interval and seed. Equivalent forms match; malformed, disallowed, out-of-domain or insufficient-domain expressions do not yield a match.
- All distinct matches are retained in stable `(error_id, concept_id)` order. No match maps to SQL `NULL`; matched error IDs are stored as a stable JSON array in the same transaction as the attempt and existing mastery/event writes.
- A hypothesis remains a hypothesis and does not independently update mastery or establish a confirmed misconception. Legacy M3 rows are not backfilled.

No missing or out-of-scope behavior was found in the reviewed T3 diff.

## Verification

- `git diff --check 53f793f..64e677a281a2773ec3c37d4c7d55755f90dc80b4` — passed.
- `cargo test --locked -p tutor-core --test error_classification` — passed, 8 tests.
- `cargo test --locked -p tutor-core --test practice_core` — passed, 5 tests.
- `cargo test --locked -p tutor-core --test practice_mastery` — passed, 6 tests.
- `cargo fmt --all -- --check` — passed.
- DeepSeek's remaining workspace gates are recorded in `docs/modules/M4/t3-handoff.md`; this review independently reran focused Rust tests and formatting, not the complete workspace gate set.

## Next step

T3 is approved. DeepSeek may implement T4 bounded prerequisite diagnosis, keeping probe history explicit, requiring two incorrect probes for a candidate gap, prioritizing error hypotheses, using stable concept-ID tie breaks, and returning Inconclusive within the six-question budget. M4 remains in BUILD and is not DONE.
