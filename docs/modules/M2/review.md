# M2 independent review

Codex reviewed handoff `89c40fb` and exercised the public checker API at product revision `b40ea07` using temporary Rust integration probes. Verdict: changes required.

| ID | Severity | Reproduction and actual outcome | Required behavior |
| --- | --- | --- | --- |
| M2-R01 | blocker | On (-1,1), seed 42, set the exercise to 0. Submit product factors `0.0000001*sin(100000000*x)` and `1`, their derivatives `10*cos(100000000*x)` and `0`, and the first derivative as the final result. Guided grading returns Verified with 20 points. Direct grading returns Incorrect at x=0.48312975754364684, expected 0, actual 8.3333604164772. | Retain component checks and compare the final result with the derivative of the original exercise for all three decomposition types. Add regression coverage for each path. |
| M2-R02 | blocker | Use the interval (1, 1 + 2*f64::EPSILON), seed 42, exercise 0 and answer `10000000000000000*(x-1.0000000000000002)`. The interval has one representable interior point. Direct grading reports Verified with 20 valid points. | Count distinct valid interior coordinates. Return Unverified when fewer than eight are available. Cover both public grading paths. |

The Developer's passing suite is recorded in test-report.md. The independent probes above exercised cases outside that suite. Return to BUILD for fixes, full gates and re-review.

## Remediation accepted

Codex inspected fix `26054e3` at handoff `88f5499` and ran `cargo test --locked -p tutor-core --test math_review_regressions`. Both tests passed. Product, quotient and composition now check the original derivative as well as the submitted decomposition. Direct and guided checking count distinct finite interior coordinates. The narrow-interval fixture yields one valid point on every path.

M2-R01 and M2-R02 are closed. The module proceeds to Owner sign-off. Windows PR CI is a separate merge gate.
