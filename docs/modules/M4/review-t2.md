# M4 T2 independent review

Date: 2026-12-20.
Reviewer: Codex, Architect and Reviewer.
Reviewed commit: `7e431ab610c2a6f221271b66791790fdcb3a1364`.
Base: `1364474` (T1 approval recorded).
Branch: `feat/m4-learner-model`.
Verdict: approved; no open blocker or major finding for T2.

## Standards

No hard violation found. BKT calculation is isolated and deterministic in `tutor-core`; database writes remain in the core; no dependency or UI change was added. New runtime paths return typed errors rather than panicking.

## Spec

T2 matches the approved BKT and persistence rules:

- Defaults are centralized at prior `0.3`, learn `0.15`, guess `0.2`, slip `0.1`, threshold `0.95`; the threshold comparison is inclusive.
- Unhinted correct and incorrect answers use the observation posterior followed by the learning transition. Hinted-correct applies only learning; hinted-incorrect uses the incorrect observation update followed by learning.
- Invalid probabilities/configuration and zero-likelihood updates return typed errors without silently clamping values.
- Eligible attempts, mastery upsert and `bkt-v1` event are written in one transaction. An Unverified attempt is saved without changing mastery or creating an event.
- Existing M3 attempt rows are not backfilled or modified; a first eligible attempt with no mastery row uses the configured prior.
- Error classification, diagnosis and scenario evaluation remain outside T2.

No missing or out-of-scope behavior was found in the reviewed T2 diff.

## Verification

- `git diff --check 1364474..7e431ab610c2a6f221271b66791790fdcb3a1364` — passed.
- `cargo test --locked -p tutor-core mastery` — passed, 6 tests selected (5 BKT unit tests plus the existing mastery-event constraint test).
- `cargo test --locked -p tutor-core --test practice_mastery` — passed, 6 integration tests.
- `cargo fmt --all -- --check` — passed.
- DeepSeek's remaining workspace gates are recorded in `docs/modules/M4/t2-handoff.md`; this review independently reran the focused Rust tests and formatting check, not the complete workspace gate set.

## Next step

T2 is approved. DeepSeek may implement T3 E1-E4 hypothesis classification using the M2 numeric comparison policy. T3 must retain every matching hypothesis, return Unknown for no match, avoid classifying Unverified answers, and persist hypotheses without treating one wrong answer as a confirmed misconception. M4 remains in BUILD and is not DONE.
