# M5 T2 independent review

Codex reviewed implementation through `95abdcd` at `c4f786f`. Changes required before T3.

## M5-T2-R01 — major, closed

Static finding in `crates/tutor-core/src/session.rs`. TutorSubmission derives Serialize and embeds the complete PracticeVerdict. An incorrect expression carries Counterexample.expected. For a constant target that value is the answer. The existing snapshot test only inspects the session, missing the sibling verdict. No Tauri exposure has been tested yet.

Reproduce with a temporary database. Make limit-removable-hole current, submit 0 and serialize the entire returned TutorSubmission. Its verdict.evidence.expected carries 4 on the first error. Expected public feedback identifies the outcome without providing the solution.

Add a failing regression before fixing the tutor serialization boundary. Keep full evidence in SQLite and preserve Practice behavior. Check another scalar item and preserve actionable Unverified field feedback. Return red and green evidence to Codex.

## T2 approved at 640c2a5

Codex reviewed fix `040d873` against the failing regression at `bff6223`. TutorVerdict omits counterexamples on incorrect submissions. The limit and circle cases retain expected values in SQLite. Unverified feedback and Practice serialization remain covered.

Independent reruns passed all 13 tutor_session tests, workspace tests, fmt, Clippy, frontend lint, typecheck and build. T3 may proceed. Native UI verification remains scheduled for T5–T6.
