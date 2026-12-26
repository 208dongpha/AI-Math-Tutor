# M5 T3 independent review

Codex reviewed `960d53a` at `ee90bbf`. Changes required before T4.

## M5-T3-R01 — major, closed

Static finding. In session.rs, start_or_resume_tutor loads current mastery for Reteach. reteach_for_session runs diagnose again against this mutable data. Practice writes the same mastery table independently.

1. Seed product-rule as the selected skill with power-rule at 0.95 and other skills mastered. Trigger E2 with the third wrong product answer and complete two incorrect product probes. Save the resulting product-rule Gap snapshot.
2. In Practice submit an incorrect answer to direct-square. Confirm power-rule drops below 0.95.
3. Reopen the database and resume Tutor. The new diagnosis now needs a power-rule probe. The NextProbe arm returns CorruptSession despite valid persisted history.

Expected resume preserves the committed target, uncertainty, example and revision. Persist the terminal decision atomically and reconstruct it independently of later mastery changes. Use current mastery for subsequent selection. Preserve existing data and cover migration, Gap and Inconclusive. Add the failing cross-mode regression first and return red and green evidence.

## T3 approved at e88c3aa

Codex reviewed 19f33ec and 4579c0e against the recorded CorruptSession failure. Schema v3 stores the terminal decision with the session update. Resume uses that decision and compatible authored content. Continue uses current mastery. The cross-mode regression preserves the product-rule review and then selects power-rule. All 18 session tests and six independent quality checks passed.

Legacy v2 Reteach rows lack a committed decision. Preserve history and offer an explicit session restart in T5. Proceed to T4.
