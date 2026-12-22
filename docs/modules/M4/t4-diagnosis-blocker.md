# M4 T4 diagnosis specification blocker

Date: 2026-12-20.
Author: DeepSeek V4.1 Flash 1214 (OpenCode), Developer and QA.
Branch: `feat/m4-learner-model`.
Base: `e84dcef` (`docs(core): approve m4 t3 classification`).
Status: resolved by Owner/Tech Lead approval on 2026-12-20. No T4 code was written while
blocked. The approved contract is now in [design.md](design.md),
[design-approval.md](design-approval.md), and [test-plan.md](test-plan.md); see the
[decision proposal](t4-decision-proposal.md).

## Inputs reviewed

- [Approved M4 design](design.md) sections 4, 6, 8 and 9.
- [Design approval](design-approval.md), including stable concept-ID tie-breaking.
- [M4 test plan](test-plan.md), M4-AC4 and M4-FP-11.
- [AI Tutor specification](../../spec/AI_TUTOR_SPEC.md) sections 6 and 7.
- Existing T1/T3/core APIs: `ExerciseCatalog` with validated 12-concept prerequisite
  graph, `ErrorHypothesis { error_id, concept_id }`, `classify_error`,
  `BktParameters::approved_defaults()` / `.meets_threshold`, and `Observation`.
  No separate `ConceptGraph`, probe-history or diagnosis type exists yet.

## Why blocked

The approved documents define the high-level order and invariants, but several key
behaviors are not determined enough to implement deterministic tests without inventing
semantics. The questions below affect the public interface, test expectations and T5
scenario format, so they need an Architect/Tech Lead decision first.

### 1. How does a pure diagnosis call obtain outcomes for new probes?

**Evidence:** Design section 4 proposes
`diagnose(graph, mastery, error_hypotheses, probe_history, budget=6) -> Diagnosis` with
`Diagnosis = Gap { concept_id, probes } | Inconclusive { probes, reason }`. There is no
`NeedProbe`/`NextProbe` result. Spec section 6 says diagnosis asks at most six questions;
design section 7/T5 says each scenario records probe outcomes and the report needs probe
sequence/count. "Probe history" could mean already-recorded past outcomes, a per-concept
outcome lookup, or a scripted outcome source.

**Options:**

- **A. Add an interactive next-probe result.** Return something like
  `NextProbe { concept_id, probes }` and let M5 ask the question and call diagnosis again
  with the outcome appended. Matches an interactive tutor loop, but changes the approved
  `Diagnosis` enum/interface and needs a new scenario-harness loop.
- **B. Explicit deterministic outcome source for a one-shot pure diagnosis.** Pass a
  structured outcome map/queue (for example explicit probe outcomes keyed or ordered for
  this call) alongside/in `probe_history`; diagnosis selects probes internally until it
  finds a gap or exhausts budget, and returns the sequence actually selected. Fits T5
  scenario evaluation and keeps `Gap`/`Inconclusive`, but the exact outcome-source shape
  and behavior when a selected probe has no outcome must be defined.
- **C. Strict history lookup only.** Treat `probe_history` as already-recorded outcomes
  and only inspect them; if the next required probe has no outcome, return an additional
  Inconclusive reason. This avoids new result variants but may not satisfy "diagnosis
  selects probes ... within six probes" without a caller loop.

**Recommendation:** Prefer B for a pure T4/T5 function that keeps `Gap`/`Inconclusive`,
with explicitly defined behavior for a missing outcome (for example typed
`Inconclusive { reason: MissingOutcome }` or caller-supplied complete outcome mapping),
unless the Architect wants A now to prepare M5.

### 2. Candidate ordering when multiple hypotheses or prerequisites compete

**Evidence:** Design section 6: "1. Order candidate concepts implicated by the error
hypotheses first. 2. Within prerequisite candidates, inspect the direct prerequisites and
select the lowest mastery probability first." Test plan: "Error-hypothesis concepts
ordered first, then prerequisite traversal selects direct prerequisites with lowest
mastery, breaking ties by stable concept-ID order." It does not say whether multiple
hypothesis concepts are ordered by T3 hypothesis order, mastery then ID, or graph order;
nor whether a hypothesis concept is probed before its unmet prerequisites.

**Options:**

- **A. Hypothesis concepts first in stable T3 order** (`error_id`, then `concept_id`), then
  prerequisite traversal by `(mastery ascending, concept_id)`, descending only after a
  confirmed gap.
- **B. Rank all candidates by `(not_hypothesis, mastery ascending, concept_id)`**, so
  hypothesis concepts are still first but tied/ordered by lowest mastery, and prerequisite
  candidates follow.
- **C. Depth-first from each hypothesis concept:** probe the hypothesis concept first; if
  it reaches the two-incorrect-probe gap rule and has unmet prerequisites, descend into
  its direct prerequisites by mastery/ID before confirming a gap.

**Recommendation:** A + C-style descent (hypothesis concepts keep stable hypothesis order;
descend only after a candidate gap has unmet prerequisites), with ties by concept ID.

### 3. Two-incorrect-probe, Correct and Unverified semantics

**Evidence:** Design section 6: "Two incorrect probes for one concept establish a
candidate gap"; "An Unverified response does not count as a correct or incorrect probe."
Design section 5/spec section 6: ask at most 6 questions; return Inconclusive when budget
is exhausted. It does not define whether incorrect probes are cumulative or consecutive,
whether a Correct probe resets progress, whether Unverified counts toward the six-question
budget, or whether existing history entries consume budget.

**Options:**

- **A. Cumulative incorrect count per concept** (a Correct probe does not erase earlier
  incorrect probes; Unverified is ignored for gap evidence). Count every question asked,
  including Unverified, toward the six-question budget; passed history counts toward the
  budget.
- **B. Consecutive incorrect streak** (a Correct probe resets the candidate's streak;
  Unverified leaves the streak unchanged). Count Unverified toward the question budget or
  exclude it—needs a separate decision.
- **C. Cumulative incorrect count but Unverified does not consume budget** (only
  Correct/Incorrect questions count as probes), with passed history entries counted only
  if they are Correct/Incorrect.

**Recommendation:** A for deterministic simplicity (cumulative incorrect evidence, every
asked question consumes budget, Unverified ignored for evidence), but confirm whether a
Correct probe should rule out the concept or merely not add evidence.

### 4. Gap descent, mastery threshold and missing mastery values

**Evidence:** Design section 6: "Descend through the graph until a gap is found whose
direct prerequisites meet the mastery threshold." Design approval: stable concept-ID
tie-break and inclusive threshold `0.95` (from T2). T4 test plan: two-probe gap,
mastered-prerequisite and six-question exhaustion tests. It is unclear whether an
unmastered prerequisite must itself receive two incorrect probes or can be declared a gap
from low mastery alone, and whether missing mastery entries use prior `0.3`.

**Options:**

- **A. Every gap needs two incorrect probe results.** If a two-incorrect-probe candidate
  has a direct prerequisite with mastery `< 0.95`, descend to the direct prerequisite
  with lowest mastery (tie by concept ID) and require two incorrect probe results for it;
  prerequisites with mastery `>= 0.95` are already met and not probed. Missing mastery
  uses configured prior `0.3`.
- **B. Low mastery + gap candidate is enough for a prerequisite gap.** If a confirmed
  candidate's direct prerequisite mastery is `< 0.95`, return that prerequisite as Gap
  without requiring two incorrect probe results (would weaken the explicit two-probe
  requirement; likely inconsistent with the spec).
- **C. Probe prerequisites regardless of mastery** (even `>= 0.95`) until two incorrect
  probes or budget, then compare; more probes but follows "each probe measures one skill"
  literally.

**Recommendation:** A: require two incorrect probes for any returned Gap, use stored
mastery with missing = configured prior `0.3`, and never probe prerequisites already at
or above inclusive `0.95`.

### 5. Shape of returned probes and Inconclusive reasons

**Evidence:** Design section 4 defines `Gap { concept_id, probes }` and
`Inconclusive { probes, reason }`; T5 expects per-case probe sequence and count, but the
element type of `probes`, whether passed history is included or only newly selected
probes, and the exact reason variants are undefined. T4 test plan mentions
"all-concepts-mastered and no-candidate cases" without naming reason values.

**Options:**

- **A. `probes: Vec<ProbeRecord>`** with `concept_id` and outcome for every probe
  selected in this diagnosis (in selection order), with a small stable reason enum such as
  `BudgetExhausted`, `AllMastered`, `NoHypotheses`/`NoCandidates`, `MissingOutcome`.
- **B. `probes: Vec<String>`** of concept IDs only; outcome lives only in the input
  history. Simpler, but T5 reporting must join outcomes from history and loses repeated
  probe pairing.

**Recommendation:** A, limited to newly selected probes in order, with explicit stable
reason variants; confirm whether `probes` should include pre-existing history entries.

### 6. Empty hypothesis set and all-mastered/no-candidate behavior

**Evidence:** Diagnosis order starts from error-hypothesis concepts; test plan expects
deterministic Inconclusive reasons for all-concepts-mastered and no-candidate cases. It
does not state whether an empty hypothesis list should immediately return Inconclusive or
select the lowest-mastery concept from the whole graph.

**Options:**

- **A. Empty hypotheses => immediate `Inconclusive { probes: [], reason: NoHypotheses }`.**
- **B. Empty hypotheses => start prerequisite traversal from the lowest-mastery concept
  in the graph** (or a caller-supplied current concept), which changes the candidate
  semantics for Unknown classification.

**Recommendation:** A unless the Architect wants diagnosis to operate without a
hypothesis candidate; the `ErrorHypothesis` API has no initial concept otherwise.

## Decision requested

Please confirm the preferred option for questions 1-6 (or amend the approved design)
before T4 implementation. In particular, question 1 determines the public `diagnose`
signature and whether a new result/outcome-source type is required; question 3 determines
the test oracle for repeated/hinted/Unverified probes; question 4 determines whether a
prerequisite can be a gap without two probes. T4 and T5 remain unimplemented; M4 stays in
`BUILD`/blocked and is not `DONE`.

## Resolution

The Owner approved the stepwise `NextProbe | Gap | Inconclusive` contract at the proposal
recorded in commit `0f84e80`. The six decision areas and implementation test oracle are
specified in `design.md` section 6 and `test-plan.md` M4-AC4. T4 is unblocked; M4 remains
in `BUILD`.
