# ADR-0006: Threat-Space Gain/Cost/Rest Modeling and Forced Defense Reduction Lemmas

## Status
Accepted

## Context
Full-width search on a `15x15` board cannot reach deep forced tactical wins (`10+` plies) due to branching factor (~200 legal moves). Allis's dependency-based threat-space representation models forcing attacks compactly by tracking each threat's `gain_square`, defensive `cost_squares`, and dependent `rest_squares`.

## Decision
Model every forcing move (`ImmediateFive`, `StraightFour`, `DoubleFour`, `ClosedFour`, `DoubleThree`, `OpenThree`) explicitly as a `ThreatInstance` (`crates/fivefold-threat/src/threat.rs`) alongside explicit `ReductionLemma` justifications (`TerminalFiveInARow`, `TerminalRenjuFoulLoss`, `UnstoppableDoubleOrStraightFour`, `ClosedFourUniqueDefense`, `OpenThreeDirectAndCounterFourReplies`, `FullLegalExhaustive`, `HeuristicCutoff`). Require `compute_forced_replies_after_threat` to verify opponent immediate five / counter-four refutations before admitting a reduction.

## Consequences
- AND nodes in `ProofDag` are compact, auditable, and reject incomplete defense sets cleanly during independent verification.
- Opponent counter-fours that beat an attacker's open-three race are always included as legal AND branches.
