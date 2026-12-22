# M5 T1 independent review

Codex reviewed `e0d5fb2` at `b4b9592`. Changes required before T2.

## M5-T1-R01 — blocker

Submit `3+x/10000000` to `limit-infinity-rational`. The requested limit is the number 3. This answer diverges at infinity. It must never receive Verified.

Static finding pending a runtime regression. In `content/tutor.json` the item permits x on (2,3). The expression branch of `grade_tutor_answer` delegates directly to numerical equivalence. Every sample differs by less than 0.0000003, below even the absolute tolerance of 0.000001. The resulting Verified verdict would award false mastery.

Require variable-free numeric expressions for scalar questions (limits, point evaluations and slopes). Preserve arithmetic such as `-6/8`, formula exercises and M2 tolerances. Return actionable field feedback. Add a failing regression first and check every scalar item. Keep preview and grading consistent in later UI work.

## M5-T1-R02 — major

For `derivative-definition-linear-quotient`, submit `(3*(2+h)+1-7)/h`. This equals 3 over the declared nonzero domain. The prompt uses h but the configured variable is x, so the grammar rejects h. Align the grammar with the question and cover both the equivalent quotient and a wrong expression. This is a formula simplification exercise.

The 24 prompts and parallel example answers were checked against their mathematics. Selection uses inclusive mastery and stable ties. Existing tests do not cover these two cases. Return both red and green evidence for independent review.
