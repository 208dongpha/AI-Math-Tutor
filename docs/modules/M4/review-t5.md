# M4: independent final review

Reviewer: Codex, Architect and Reviewer  
Reviewed branch: `feat/m4-learner-model`  
Reviewed HEAD: `b4d94badf91a7b3c576405d2018f9bab02a62c90`  
T5 implementation/evidence commit: `46bc953bcc11eaf523ba209ffdaf41eb9760cd96`  
Verdict: **APPROVED for Owner/Tech Lead sign-off**. M4 is not merged and is not `DONE`.

## Scope reviewed

- T5 scenario fixture validation, outcome scripting, stepwise M4 execution, prerequisite-only baseline, metric aggregation and deterministic evidence generation.
- T5 regression tests and the committed 20-case evidence.
- M4 test report, walkthrough, handoff, README and final status against the approved M4 design and `AGENTS.md`.
- Earlier T1-T4 review records and their approval/remediation history.

## Findings

No open blocker or major finding. The expected labels are recorded separately in the fixture; missing or exhausted probe scripts return typed errors. The baseline starts from each case's declared `startingConceptId`, ignores error hypotheses, and uses the same scripted per-concept outcomes, BKT updates and six-probe rules. Evidence is reproducible and reports explicit denominators, per-case outcomes, baseline wins and synthetic-data limitations. T1-T4 prior review records show their findings resolved or approved.

**Minor, non-blocking note:** `evaluate_scenarios` validates each fixture graph against the built-in catalog but accepts a separate `ConceptGraph` argument for execution without checking that argument against the catalog. The committed CLI obtains that argument from `built_in_catalog()`, so the reviewed evidence path uses the intended graph. Keep the inputs coupled or validate the supplied graph if this helper becomes a reusable API.

## Independent verification

Commands run on the reviewed worktree:

```text
cargo test --locked -p tutor-core --test m4_evaluation
  5 passed, 0 failed
cargo run --locked -p tutor-core --example m4_eval -- --check
  eval/m4 evidence is up to date (20 scenarios)
cargo test --locked --workspace
  exit 0; 130 Rust tests passed
cargo fmt --all -- --check
  exit 0
cargo clippy --locked --workspace --all-targets -- -D warnings
  exit 0
git diff --check e4b3e86..HEAD
  exit 0
```

The final QA report records frontend checks and the author's full gate run. Independent review did not rerun npm checks. CI for the final docs commit is not recorded. These remain accurately listed as limitations rather than claimed as independently verified.

## Sign-off boundary

The synthetic evaluation measures only the hand-authored scenarios; it does not establish learner improvement. BKT values and thresholds remain uncalibrated. M4 has no learner-facing diagnosis flow and the current exercise catalog covers four of twelve concepts. Owner/Tech Lead sign-off and merge remain outstanding.
