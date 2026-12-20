# M3 Practice

Proposed for Kai's approval. The [specification](../../spec/AI_TUTOR_SPEC.md) assigns M3 exercise content, guided input and the complete ask/check/save loop. M2 supplies expression normalization and numerical grading. M4 owns mastery and diagnosis.

## What the learner does

Open Practice, read the function and its interval, then enter an answer. For a product or quotient the form asks for both factors or numerator and denominator, their derivatives, and the result. For a composition it asks for the outer and inner functions, their derivatives in the indicated variables, and the result.

Preview shows the interpreted formulas through the existing KaTeX renderer. Editing any field invalidates its confirmation. Check answer grades the confirmed fields and saves one attempt. Show a numerical match with its valid point count, an incorrect result with its stage and counterexample, or the reason the checker could not verify the answer. Keep the exercise and draft available for revision. Next exercise advances explicitly.

## Data and boundaries

- Store reviewed templates in `content/derivatives.json` with stable exercise and concept IDs, input form, function, finite interval and allowed functions. Include direct, product, quotient and composition exercises. Validate IDs, references, grammar and interval before serving content. Use a reproducible order for M3.
- Keep exercise lookup, normalization, M2 grading and attempt persistence in `tutor-core`. React sends the exercise ID and named answers. Rust supplies the canonical function, sampling seed and interval from local content. Preview and grading use the same normalization path. Produce display math from validated tokens with grouping preserved.
- Thin Tauri commands expose exercise loading, preview and submission. Return typed errors for unknown IDs, malformed requests and unavailable storage. A malformed expression should identify its field so the learner can edit it. Preserve M2's three verdicts for submissions.
- Persist the exercise snapshot including seed and interval, submitted fields, concept ID, verdict and evidence in the existing SQLite attempts table. Return the saved attempt ID after commit. On write failure preserve the draft and show a retry action. Disable duplicate submissions in flight. Reopening the database must preserve the row. M4 will add mastery changes to the same transaction.
- Practice works with Ollama stopped. Reuse existing navigation, focus behavior, themes and math rendering. Keep user-facing strings in English per the project agreement.

## Feature tasks and evidence

| Task | Deliverable | Acceptance check |
| --- | --- | --- |
| T1 | Load exercise templates and validate the catalog | All four input forms have runnable fixtures. Duplicate IDs, unknown functions and invalid intervals produce clear errors. |
| T2 | Preview, grade and persist submissions in core | Test correct, incorrect and unverified outcomes, alternative valid decompositions, an unavailable database and reopening a temporary database. Inspect saved payloads and row counts. |
| T3 | Wire Practice into the desktop UI | Demonstrate ask, preview, edit, confirm, check, save and next with Ollama stopped. Check keyboard operation, narrow layout, duplicate clicks and visible save failures. |
| T4 | Verification and handoff | Record a native desktop walkthrough and the saved attempt from the same run, all quality gates, known limitations and the English module walkthrough. |

## Owner acceptance example

For the exercise on the derivative of x squared, entering `2x` previews the product of two and x and returns numerical match. A second submission of `x` shows a sampled counterexample. Confirm that both attempts survive reopening the database. Repeat with a guided exercise and an incorrect component derivative to verify that the UI identifies the relevant field.

The main risks are differences between preview and grading, stale confirmation after an edit, and displaying success before storage commits. Each risk has a check in T2 or T3. The desktop release follows module approval and passing CI on main.
