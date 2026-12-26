# M5 Tutor design

Proposed for Kai's approval. Implements [spec sections 4–7, 11 and 13](../../spec/AI_TUTOR_SPEC.md) on top of M4. Acceptance requires a complete learning loop with the LLM disabled.

## Decisions for approval

1. Add a Tutor view alongside free Practice. Start with the lowest mastery below 0.95 whose direct prerequisites are all at least 0.95. Use prior 0.3 for missing values and concept ID for ties. Fresh profiles start at algebraic manipulation. Rotate exercises within a skill, avoiding immediate repeats. When all skills meet threshold, show completion and offer Practice.
2. Cover all twelve skills with at least two distinct, reviewed single-skill items each, including prepared hints and a worked parallel example. Keep the four existing Practice items and IDs. Use M2 grading for derivative forms. For prerequisites use author-verified expression targets and the M4 equivalence checker on a declared domain. For example, ask for the value of a specific limit as a constant. For implicit differentiation use a specified point and ask for the slope there. Never infer a limit by sampling near a singularity. Review targets, domains and worked solutions by hand before release.
3. Resume one local session after restart. Use an additive versioned SQLite migration for the current item, phase, hint level, item rotation, hypotheses, ordered probe records, active probe, revision and content version. Preserve M3/M4 data. Incompatible content requires explicit session restart without deleting learning history.

## Transitions

| Event | Rust decision |
| --- | --- |
| Start or resume | Return a committed snapshot. Present the selected exercise and require KaTeX preview and confirmation after edits. |
| Checking → Unverified | Keep the same exercise, hints and wrong count. Ask for a rewrite. No mastery change. |
| Checking → Correct | Apply M4 once using the hint level already shown. Select again using updated mastery and clear exercise counters. |
| First or second Incorrect | Record with the previous hint level. Show a guiding question, then a rule reminder. Return to the same item. |
| Third Incorrect | Use that answer's hypotheses and start diagnosis with empty probe history. The original attempt is outside the six-probe budget. |
| NextProbe | Present one item for that skill, rotating on repeats. Each completed probe consumes one slot including Unverified. Apply BKT only to scored outcomes at hint level zero. Call M4 again with updated mastery. Never start nested diagnosis. |
| Gap or Inconclusive | Reteach the identified skill or review the original skill with uncertainty stated. Show a detailed parallel example. Continue with normal selection and reset the episode. |

## Interfaces and failure handling

- Rust owns transitions in `tutor-core`. Proposed commands `start_or_resume_tutor`, `preview_tutor_answer`, `submit_tutor_answer` and `continue_tutor` return public snapshots or field-aware API errors. Submit accepts session ID, revision and confirmed fields. Rust resolves item, phase and hint level. Never serialize hidden targets, templates or future hints.
- Extract the existing attempt write into a shared transaction helper. Commit attempt, mastery, event and session revision together. Reject stale or duplicate submissions before writing. On save failure preserve the draft and allow retry. Resume from committed state after interruption.
- Prepared content works immediately with zero model calls when disabled. Optional Ollama phrasing uses the existing timeout and at most one retry across the request. Accept only strict bounded JSON with a single text field. Keep formulas and worked steps authored. Reject invalid, empty or answer-revealing hints and fall back to prepared content. Ignore stale responses. No network wait inside a transaction. Retrieval and document citations belong to M6.
- English, keyboard-accessible Dusk UI with existing math rendering. Announce feedback, restore focus and keep the current step visible on narrow screens.

## Delivery and evidence

| Task | Verification required |
| --- | --- |
| T1 Content and selection | Validate coverage, targets, domains, ties, fresh profile, rotation, all-mastered and missing content. |
| T2 Session and persistence | Table-driven transitions, hint-aware BKT, rollback, duplicate submit, migration and reopen at each phase. |
| T3 Diagnosis and reteaching | Trace Gap, no hypotheses and exhausted budget, including a sixth-probe Gap and Unverified. Verify one event per eligible submission. |
| T4 Hint delivery | Fake client checks disabled zero calls, timeout, malformed JSON, stale replies, fallback and retry ceiling. |
| T5 Tauri and Tutor UI | Verify payload boundaries, confirmation, field errors, keyboard navigation, responsive layout and preserved Practice behavior. |
| T6 QA and walkthrough | Demonstrate a complete native Windows session with Ollama stopped, including restart, both hints, diagnosis, reteaching and next item. Record DB evidence, quality gates, limitations and seven-section walkthrough. |

Main risks are inaccurate authored mathematics, repeated questions inflating confidence and model text revealing answers. Keep authored content independently reviewable, log repeated item IDs and treat numerical verdicts and BKT estimates as limited evidence. No claim of learner improvement.
