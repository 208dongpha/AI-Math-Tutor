Module: M4
State: BLOCKED
Next actor: Codex, Architect and Reviewer, clarify T4 diagnosis semantics with Owner/Tech Lead
Branch: feat/m4-learner-model
Notes: T4 implementation stopped before coding because key diagnosis behavior is underspecified in docs/modules/M4/design.md and test-plan.md. Detailed questions/options are in docs/modules/M4/t4-diagnosis-blocker.md. M4 is not DONE.

Problem:
The pure diagnosis interface and probe semantics are underspecified: how a `Gap | Inconclusive` function obtains outcomes for newly selected probes from `probe_history`; ordering among multiple error-hypothesis concepts versus prerequisites; whether two incorrect probes are cumulative/consecutive and whether Unverified consumes the six-question budget; whether an unmastered prerequisite requires two probes or low mastery alone; exact `probes` element shape and Inconclusive reason variants; and empty-hypothesis behavior.

Evidence:
docs/modules/M4/design.md sections 4 and 6 define `diagnose(graph, mastery, error_hypotheses, probe_history, budget=6) -> Gap { concept_id, probes } | Inconclusive { probes, reason }` and high-level order/rules, but do not define probe-outcome supply or these edge semantics. docs/modules/M4/test-plan.md M4-AC4 requires ordering/tie/two-probe/budget tests; T1/T3 APIs only provide the validated concept graph, `ErrorHypothesis`, BKT/mastery functions and persisted attempts.error_ids (no probe-history/diagnosis type exists yet). Implementing now would require guessing public behavior and T5 scenario format.

Options (with trade-offs):
1. Probe outcome supply: (A) add `NextProbe` interactive result and let M5 loop, but changes approved Diagnosis enum; (B) explicit deterministic one-shot outcome source while keeping Gap/Inconclusive, best for T4/T5 but needs missing-outcome rule; (C) strict past-history lookup with extra Inconclusive reason, may not let diagnosis select probes within budget.
2. Ordering: (A) hypothesis concepts first in stable T3 order then prerequisites by mastery/ID with descent only after a gap; (B) rank all candidates by (is-not-hypothesis, mastery, concept ID); (C) depth-first probe hypothesis concept, then descend unmet prerequisites.
3. Two-probe/Unverified/budget: (A) cumulative incorrect count, Correct does not reset, Unverified ignored for evidence, all asked questions consume budget; (B) consecutive incorrect streak with Correct reset; (C) cumulative incorrect but Unverified does not consume budget/history entries only count when decisive.
4. Gap/mastery: (A) every Gap needs two incorrect probes; descend to lowest-mastery direct prerequisite when candidate gap has prereq < 0.95; mastered >= 0.95 skipped; missing mastery = prior 0.3; (B) low-mastery prereq is Gap without two probes (inconsistent with two-probe rule); (C) probe prerequisites regardless of mastery.
5. Output/reasons: (A) `probes: Vec<ProbeRecord{concept_id,outcome}>` of newly selected probes with stable reason enum; (B) `Vec<String>` concept IDs joined to history.
6. Empty hypotheses: (A) immediate Inconclusive NoHypotheses; (B) traverse whole graph from lowest-mastery concept.

Recommendation:
Adopt explicit deterministic one-shot outcome source (1B) unless Architect wants interactive NextProbe for M5; hypothesis-first stable ordering with descent after confirmed gap (2A); cumulative incorrect evidence with Unverified ignored for evidence but all questions counting toward budget (3A); every Gap requires two incorrect probes with mastered direct prerequisites >= 0.95 skipped and missing mastery = prior 0.3 (4A); probes as ordered `ProbeRecord`s of newly selected probes with explicit reason enum (5A); empty hypotheses => NoHypotheses (6A). Confirm or amend before T4 implementation.
