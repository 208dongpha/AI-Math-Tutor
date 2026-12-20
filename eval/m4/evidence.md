# M4 scenario evaluation evidence

Generated deterministically from `eval/m4/scenarios.json` (20 hand-labeled synthetic scenarios). Expected labels are authored independently of implementation output; synthetic scenarios evaluate algorithm behavior and do not measure or prove learner improvement.

## Algorithms

- **M4 model:** approved stepwise `diagnose` API. Error hypotheses keep T3 `(error_id, concept_id)` priority; two cumulative Incorrect probes are required for a Gap; direct prerequisites use inclusive 0.95 mastery; Unverified consumes budget without evidence; six-question budget.
- **Prerequisite-only baseline:** starts at each scenario's explicit `startingConceptId` (original exercise concept) and ignores `errorHypotheses`; otherwise uses the same scripted per-concept outcome queues, T2 BKT updates after each probe (Unverified leaves mastery unchanged), six-question budget, two-Incorrect Gap rule, inclusive threshold and lowest-mastery/concept-ID prerequisite descent. It tests how much hypothesis prioritization contributes versus mastery-only prerequisite traversal; it is not a learner model or a claim about real learners.

## Aggregate metrics

Denominators: `expected_gap_count` is the number of scenarios labeled Gap; `scenario_count` is all 20 scenarios. Mean probes is total probes divided by all 20 scenarios.

| Algorithm | Exact gap matches / expected gaps | Exact outcome matches / all scenarios | Total probes | Mean probes / 20 | Inconclusive / 20 |
| --- | --- | --- | --- | --- | --- |
| M4 model | 15/17 (88.2%) | 18/20 (90.0%) | 78 | 3.90 | 5/20 (25.0%) |
| Prerequisite-only baseline | 9/17 (52.9%) | 11/20 (55.0%) | 69 | 3.45 | 4/20 (20.0%) |

## Per-case evidence

### S01 — Power-rule hypothesis with its prerequisite mastered; direct gap in two probes.

- Starting concept: `power-rule`
- Expected (hand-authored): Gap power-rule
- M4 model: Gap power-rule (exact match: yes); probes (2): power-rule:incorrect -> power-rule:incorrect
- Prerequisite-only baseline: Gap power-rule (exact match: yes); probes (2): power-rule:incorrect -> power-rule:incorrect

### S02 — Chain-rule hypothesis with an unmet function-composition prerequisite; baseline starts at quotient-rule and finds product-rule instead.

- Starting concept: `quotient-rule`
- Expected (hand-authored): Gap function-composition
- M4 model: Gap function-composition (exact match: yes); probes (4): chain-rule:incorrect -> chain-rule:incorrect -> function-composition:incorrect -> function-composition:incorrect
- Prerequisite-only baseline: Gap product-rule (exact match: no); probes (4): quotient-rule:incorrect -> quotient-rule:incorrect -> product-rule:incorrect -> product-rule:incorrect

### S03 — Unsorted E2/E3 hypotheses resolve to product-rule first in T3 order; baseline starts at trigonometric-derivatives.

- Starting concept: `trigonometric-derivatives`
- Expected (hand-authored): Gap product-rule
- M4 model: Gap product-rule (exact match: yes); probes (2): product-rule:incorrect -> product-rule:incorrect
- Prerequisite-only baseline: Gap trigonometric-derivatives (exact match: no); probes (2): trigonometric-derivatives:incorrect -> trigonometric-derivatives:incorrect

### S04 — Same-error E2 hypotheses tie and resolve by concept ID to product-rule before quotient-rule; baseline starts at quotient-rule.

- Starting concept: `quotient-rule`
- Expected (hand-authored): Gap product-rule
- M4 model: Gap product-rule (exact match: yes); probes (2): product-rule:incorrect -> product-rule:incorrect
- Prerequisite-only baseline: Gap quotient-rule (exact match: no); probes (2): quotient-rule:incorrect -> quotient-rule:incorrect

### S05 — Chain-rule prerequisites power-rule and function-composition tie at 0.6; concept-ID tie break descends to function-composition.

- Starting concept: `chain-rule`
- Expected (hand-authored): Gap function-composition
- M4 model: Gap function-composition (exact match: yes); probes (4): chain-rule:incorrect -> chain-rule:incorrect -> function-composition:incorrect -> function-composition:incorrect
- Prerequisite-only baseline: Gap function-composition (exact match: yes); probes (4): chain-rule:incorrect -> chain-rule:incorrect -> function-composition:incorrect -> function-composition:incorrect

### S06 — Chain-rule hypothesis chooses the lower-mastery power-rule prerequisite (0.4 vs 0.6); baseline starts directly at power-rule.

- Starting concept: `power-rule`
- Expected (hand-authored): Gap power-rule
- M4 model: Gap power-rule (exact match: yes); probes (4): chain-rule:incorrect -> chain-rule:incorrect -> power-rule:incorrect -> power-rule:incorrect
- Prerequisite-only baseline: Gap power-rule (exact match: yes); probes (2): power-rule:incorrect -> power-rule:incorrect

### S07 — Recursive descent chain-rule to function-composition to algebraic-manipulation; gap completes on probe six.

- Starting concept: `chain-rule`
- Expected (hand-authored): Gap algebraic-manipulation
- M4 model: Gap algebraic-manipulation (exact match: yes); probes (6): chain-rule:incorrect -> chain-rule:incorrect -> function-composition:incorrect -> function-composition:incorrect -> algebraic-manipulation:incorrect -> algebraic-manipulation:incorrect
- Prerequisite-only baseline: Gap algebraic-manipulation (exact match: yes); probes (6): chain-rule:incorrect -> chain-rule:incorrect -> function-composition:incorrect -> function-composition:incorrect -> algebraic-manipulation:incorrect -> algebraic-manipulation:incorrect

### S08 — Incorrect, Correct, Correct, Correct, Unverified, Incorrect for product-rule; second cumulative Incorrect on probe six yields Gap.

- Starting concept: `product-rule`
- Expected (hand-authored): Gap product-rule
- M4 model: Gap product-rule (exact match: yes); probes (6): product-rule:incorrect -> product-rule:correct -> product-rule:correct -> product-rule:correct -> product-rule:unverified -> product-rule:incorrect
- Prerequisite-only baseline: Gap product-rule (exact match: yes); probes (6): product-rule:incorrect -> product-rule:correct -> product-rule:correct -> product-rule:correct -> product-rule:unverified -> product-rule:incorrect

### S09 — One Incorrect followed by five Unverified outcomes exhausts the six-question budget without a gap.

- Starting concept: `power-rule`
- Expected (hand-authored): Inconclusive BudgetExhausted
- M4 model: Inconclusive BudgetExhausted (exact match: yes); probes (6): power-rule:incorrect -> power-rule:unverified -> power-rule:unverified -> power-rule:unverified -> power-rule:unverified -> power-rule:unverified
- Prerequisite-only baseline: Inconclusive BudgetExhausted (exact match: yes); probes (6): power-rule:incorrect -> power-rule:unverified -> power-rule:unverified -> power-rule:unverified -> power-rule:unverified -> power-rule:unverified

### S10 — Wrong product-rule hypothesis gets six Correct outcomes while the actual power-rule gap is found by baseline starting at power-rule.

- Starting concept: `power-rule`
- Expected (hand-authored): Gap power-rule
- M4 model: Inconclusive BudgetExhausted (exact match: no); probes (6): product-rule:correct -> product-rule:correct -> product-rule:correct -> product-rule:correct -> product-rule:correct -> product-rule:correct
- Prerequisite-only baseline: Gap power-rule (exact match: yes); probes (2): power-rule:incorrect -> power-rule:incorrect

### S11 — No error hypotheses: approved M4 contract returns Inconclusive(NoHypotheses) without probing; baseline still starts from algebraic-manipulation.

- Starting concept: `algebraic-manipulation`
- Expected (hand-authored): Inconclusive NoHypotheses
- M4 model: Inconclusive NoHypotheses (exact match: yes); probes (0): (none)
- Prerequisite-only baseline: Gap algebraic-manipulation (exact match: no); probes (2): algebraic-manipulation:incorrect -> algebraic-manipulation:incorrect

### S12 — Product-rule cumulative evidence survives a Correct probe and reaches Gap on probe three; baseline starts at quotient-rule.

- Starting concept: `quotient-rule`
- Expected (hand-authored): Gap product-rule
- M4 model: Gap product-rule (exact match: yes); probes (3): product-rule:incorrect -> product-rule:correct -> product-rule:incorrect
- Prerequisite-only baseline: Gap quotient-rule (exact match: no); probes (2): quotient-rule:incorrect -> quotient-rule:incorrect

### S13 — Correct prerequisite probes raise sum-and-constant-rules and power-rule over 0.95 via BKT between calls, yielding product-rule Gap in four probes; baseline quotient-rule sees six Correct outcomes.

- Starting concept: `quotient-rule`
- Expected (hand-authored): Gap product-rule
- M4 model: Gap product-rule (exact match: yes); probes (4): product-rule:incorrect -> product-rule:incorrect -> sum-and-constant-rules:correct -> power-rule:correct
- Prerequisite-only baseline: Inconclusive BudgetExhausted (exact match: no); probes (6): quotient-rule:correct -> quotient-rule:correct -> quotient-rule:correct -> quotient-rule:correct -> quotient-rule:correct -> quotient-rule:correct

### S14 — Both direct prerequisites of chain-rule are exactly 0.95; inclusive threshold yields Gap after two Incorrect probes.

- Starting concept: `chain-rule`
- Expected (hand-authored): Gap chain-rule
- M4 model: Gap chain-rule (exact match: yes); probes (2): chain-rule:incorrect -> chain-rule:incorrect
- Prerequisite-only baseline: Gap chain-rule (exact match: yes); probes (2): chain-rule:incorrect -> chain-rule:incorrect

### S15 — Power-rule prerequisite 0.949999 is below threshold, so chain-rule descends to power-rule; baseline starts at function-composition.

- Starting concept: `function-composition`
- Expected (hand-authored): Gap power-rule
- M4 model: Gap power-rule (exact match: yes); probes (4): chain-rule:incorrect -> chain-rule:incorrect -> power-rule:incorrect -> power-rule:incorrect
- Prerequisite-only baseline: Gap function-composition (exact match: no); probes (2): function-composition:incorrect -> function-composition:incorrect

### S16 — Recursive descent reaches algebraic-manipulation but one Incorrect plus one Unverified for it at probe six leaves no gap.

- Starting concept: `chain-rule`
- Expected (hand-authored): Inconclusive BudgetExhausted
- M4 model: Inconclusive BudgetExhausted (exact match: yes); probes (6): chain-rule:incorrect -> chain-rule:incorrect -> function-composition:incorrect -> function-composition:incorrect -> algebraic-manipulation:incorrect -> algebraic-manipulation:unverified
- Prerequisite-only baseline: Inconclusive BudgetExhausted (exact match: yes); probes (6): chain-rule:incorrect -> chain-rule:incorrect -> function-composition:incorrect -> function-composition:incorrect -> algebraic-manipulation:incorrect -> algebraic-manipulation:unverified

### S17 — First hypothesis branch product-rule consumes six Correct outcomes; M4 exhausts budget without testing second hypothesis, while baseline starts at trigonometric-derivatives and finds its gap.

- Starting concept: `trigonometric-derivatives`
- Expected (hand-authored): Gap trigonometric-derivatives
- M4 model: Inconclusive BudgetExhausted (exact match: no); probes (6): product-rule:correct -> product-rule:correct -> product-rule:correct -> product-rule:correct -> product-rule:correct -> product-rule:correct
- Prerequisite-only baseline: Gap trigonometric-derivatives (exact match: yes); probes (2): trigonometric-derivatives:incorrect -> trigonometric-derivatives:incorrect

### S18 — Power-rule hypothesis finds Gap in two probes; baseline starting at exponential-logarithmic-derivatives sees six Correct outcomes.

- Starting concept: `exponential-logarithmic-derivatives`
- Expected (hand-authored): Gap power-rule
- M4 model: Gap power-rule (exact match: yes); probes (2): power-rule:incorrect -> power-rule:incorrect
- Prerequisite-only baseline: Inconclusive BudgetExhausted (exact match: no); probes (6): exponential-logarithmic-derivatives:correct -> exponential-logarithmic-derivatives:correct -> exponential-logarithmic-derivatives:correct -> exponential-logarithmic-derivatives:correct -> exponential-logarithmic-derivatives:correct -> exponential-logarithmic-derivatives:correct

### S19 — Product-rule descends to unmet sum-and-constant-rules (0.6 vs power-rule 0.95) and returns Gap there; baseline starts at sum-and-constant-rules.

- Starting concept: `sum-and-constant-rules`
- Expected (hand-authored): Gap sum-and-constant-rules
- M4 model: Gap sum-and-constant-rules (exact match: yes); probes (4): product-rule:incorrect -> product-rule:incorrect -> sum-and-constant-rules:incorrect -> sum-and-constant-rules:incorrect
- Prerequisite-only baseline: Gap sum-and-constant-rules (exact match: yes); probes (2): sum-and-constant-rules:incorrect -> sum-and-constant-rules:incorrect

### S20 — Product-rule reaches Gap on probe five despite two Unverified outcomes; baseline starts at power-rule and reaches power-rule Gap in three.

- Starting concept: `power-rule`
- Expected (hand-authored): Gap product-rule
- M4 model: Gap product-rule (exact match: yes); probes (5): product-rule:unverified -> product-rule:incorrect -> product-rule:correct -> product-rule:unverified -> product-rule:incorrect
- Prerequisite-only baseline: Gap power-rule (exact match: no); probes (3): power-rule:incorrect -> power-rule:unverified -> power-rule:incorrect

## Interpretation limits

- These are synthetic scripted outcomes, not observed learner data; no learner-improvement claim is made.
- BKT parameters are uncalibrated initial assumptions and mastery values are model estimates.
- The table reports measured results only; whether M4 matches more expected labels or uses more probes than the baseline is stated by the numbers above, without asserting a general superiority claim.
