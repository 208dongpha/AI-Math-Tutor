# M4 design approval

Status: approved for BUILD.
Approver: Kai, Owner and Tech Lead.
Date: 2026-12-20.
Design commit: `186fb8b` (`docs(core): propose m4 learner model design`).
Branch: `feat/m4-learner-model`.

The Owner approved the M4 learner model and diagnosis design and authorized implementation to proceed.

Approved decisions:

- Extend the derivative content schema with prerequisite links, keywords, skill/concept links, and E1–E4 incorrect-answer templates.
- For a hinted incorrect answer, apply the standard BKT incorrect-observation update and preserve the hint level.
- Preserve legacy M3 attempts without inventing missing hint or error data. Initialize mastery from the configured prior until eligible M4 evidence is recorded.
- Use stable concept-ID ordering to break equal-mastery diagnosis ties.
- Keep the twenty-scenario comparison against a prerequisite-only baseline. Report measured results without claiming improvement unless the evidence supports it.

The approved BKT parameters remain the spec defaults and are explicitly uncalibrated. Changes to these decisions, BKT parameters, or the six-probe diagnosis limit require renewed design review.

## T4 diagnosis contract approval

Date: 2026-12-20.
Decision source: Owner/Tech Lead approval in response to the proposal at commit `0f84e80`.
Approved proposal: [t4-decision-proposal.md](t4-decision-proposal.md).

The Owner approved the deterministic stepwise `NextProbe | Gap | Inconclusive` API and
its rules as written in the proposal: per-session ordered probe history; the caller
applies BKT between calls; six total questions including Unverified; cumulative
Incorrect evidence; T3-stable hypothesis ordering; prerequisite descent by lowest
mastery with concept-ID ties; two Incorrect outcomes required for every Gap; missing
mastery uses prior `0.3`; and no hypotheses returns `NoHypotheses`. T4 returns concept
IDs only; M5 owns supplying one-skill question content.
