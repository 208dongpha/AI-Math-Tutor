# M4 T4 diagnosis decision proposal

Status: proposed; awaiting Owner/Tech Lead approval. No T4 implementation is authorized yet.
Author: Codex, Architect and Reviewer.
Date: 2026-12-20.
Branch: `feat/m4-learner-model`.
Source blocker: [t4-diagnosis-blocker.md](t4-diagnosis-blocker.md).

## Proposed public behavior

Use a pure, stepwise API that returns one next concept to probe, then a terminal result:

```text
diagnose(graph, mastery, error_hypotheses, probe_history)
    -> NextProbe { concept_id, probes }
     | Gap { concept_id, probes }
     | Inconclusive { probes, reason }

ProbeRecord { concept_id, outcome }
ProbeOutcome = Correct | Incorrect | Unverified
```

`probe_history` contains completed probes from the current diagnosis session only, in the order asked. Past practice attempts are represented in the supplied mastery map and are not counted toward the six-question diagnosis budget. The caller applies the normal T2 BKT update after each submitted probe, then calls `diagnose` with updated mastery and appended history. The diagnosis function itself is deterministic and does not mutate mastery or invent outcomes. T5 can drive the same interface from a fixed scripted scenario; M5 can ask the returned next probe interactively.

## Proposed decision rules

1. **Question budget:** count every completed probe in `probe_history`, including `Unverified`. The hard limit is six. If six probes are recorded without a gap, return `Inconclusive { reason: BudgetExhausted }`. If fewer than six are recorded and another is needed, return one `NextProbe`.
2. **Evidence:** count incorrect outcomes cumulatively per concept. `Correct` does not erase an earlier incorrect outcome. `Unverified` adds no correct or incorrect evidence but consumes one question from the budget.
3. **Candidate order:** start with error-hypothesis concepts in T3's stable `(error_id, concept_id)` order. Work one hypothesis branch at a time. A concept becomes a candidate gap only after two incorrect probes for that concept.
4. **Prerequisite descent:** after a candidate has two incorrect probes, return it as `Gap` if all its direct prerequisites have mastery `>= 0.95`. Otherwise choose the direct prerequisite with mastery `< 0.95` and lowest probability, breaking ties by concept ID, and probe that prerequisite. Missing mastery means the approved prior `0.3`. Apply the same two-incorrect rule recursively to a prerequisite before it can be returned as `Gap`.
5. **Probe selection:** if the active concept has fewer than two incorrect probe records, return it as `NextProbe`. Once a candidate has two incorrect probes and an unmet prerequisite, descend as in rule 4. If there is no error hypothesis, return `Inconclusive { reason: NoHypotheses }` with no probes.
6. **Output history:** every result includes the complete ordered `ProbeRecord` history supplied for this diagnosis. `NextProbe.concept_id` identifies the question the caller should ask next; that next outcome is not included until the next call.
7. **Hypothesis meaning:** a `Gap` remains a model conclusion from numerical mastery and probe evidence, not proof of a misconception. The two-incorrect rule is required for every returned gap; no concept is declared a gap from low mastery alone.

## Rationale and trade-offs

The stepwise API avoids requiring the pure algorithm to invent learner outcomes or receive a complete outcome script before it knows which concept to test. It keeps adaptive question selection inside Rust, lets the caller update mastery through the already-approved BKT path, and gives the T5 harness a reproducible loop over fixed outcomes. It adds `NextProbe` to the proposed T4 result type, so the design and M4-AC4 test oracle must be updated after approval.

The cumulative evidence rule follows the spec's wording, “two incorrect probe answers,” without adding a consecutive-streak requirement. Correct evidence does not cancel an earlier wrong answer; mastery changes independently through BKT. This can require repeated probes for one hypothesis and may exhaust the six-question limit, in which case the explicit result is Inconclusive.

With multiple hypotheses, the first hypothesis branch in T3 order keeps priority until it yields a gap or the six-question budget is exhausted. Later hypotheses may therefore remain untested if the first branch consumes the budget. This favors stable, reproducible hypothesis priority over broad but shallow coverage.

The strict empty-hypothesis result prevents T4 from silently guessing a starting concept when T3 returned Unknown. Supporting diagnosis without hypotheses would require a separately approved entry concept or graph-wide search rule.

T4 returns concept IDs and outcomes, not exercise prompts. This keeps diagnosis pure and makes T5 scenarios explicit. M5 must provide a one-skill question for the returned concept; the current M3 catalog has exercises for only four of the twelve concepts, so expanding real probe content belongs in the approved M5 scope or a separately approved content task.

## Approval requested

Approve or amend this contract before Codex updates the approved M4 design/test plan and assigns implementation back to DeepSeek. Until then, `docs/STATUS.md` remains `BLOCKED` and no T4 code should be written.
