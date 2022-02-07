# Walkthrough 02: RIF Renju Recursive Foul Detection and VCF Defense

This walkthrough traces how Fivefold resolves Renju forbidden move precedence (`3-3`, `4-4`, overline, and exact-5 overrides) and verifies tactical VCF wins and forced defenses.

## 1. Legality Check Entry Point

When `RuleProfileId::RenjuRifDirect` or `RuleProfileId::RenjuRifSoosyrv8` is active (`crates/fivefold-core/src/renju.rs`):
1. Empty-cell and turn checks run first on `Board`.
2. If the moving color is `Color::White`, no move is forbidden and any length >= 5 wins immediately.
3. If the moving color is `Color::Black`, `renju.rs` executes strict RIF precedence:
   - Any exact length-5 contiguous alignment wins immediately and suppresses fouls on intersecting axes.
   - Without an exact 5, length >= 6 triggers `MoveRejectReason::OverlineFoul`.
   - Two or more distinct fours (straight or broken) trigger `MoveRejectReason::DoubleFourFoul`.
   - Two or more recursive true open threes trigger `MoveRejectReason::DoubleThreeFoul`.

![Recursive RIF Renju Foul Evaluation](../diagrams/rendered/04-renju-recursive-foul.svg)

## 2. Inspecting Illegal Foul Trees Live

- **Backend**: `POST /api/games/{id}/analyze` or `fivefold-core::renju_diagnostics` explains every empty candidate in the active envelope, marking false vs true double-threes ([renju_diagnostics.rs](../../crates/fivefold-core/src/renju_diagnostics.rs)).
- **Curated curriculum**: The 16 official RIF edge cases live in [renju_curriculum.rs](../../crates/fivefold-core/src/renju_curriculum.rs) and load directly inside the `RenjuCurriculumPanel` UI component or `PracticePanel`.
- **Differential assurance**: `SlowBoardOracle` ([oracle.rs](../../crates/fivefold-core/src/oracle.rs)) independently recomputes line patterns from raw board cells, verified across random sequences by `fivefold-cli differential-check`.

## 3. Running VCF / VCT / df-pn Proof Search

When searching for a forced sequence (`crates/fivefold-threat/src/vcf.rs`, `vct.rs`, `dfpn.rs`):
1. Threat extraction identifies attacker fours/threes (`gain` squares) and exact legal defender replies (`cost` squares) ([threat_algebra.rs](../../crates/fivefold-threat/src/threat_algebra.rs)).
2. Under Renju profiles, any Black VCF extension or double-three reply that lands on a forbidden square is rejected **during proof search** and **during independent verification** (`renju_vcf_verifier.rs`).
3. If no exact proof finishes within node/depth limits, `ProofCertificate` returns `ProofStatus::Unresolved` honestly rather than fabricating a win.

![Threat Gain, Cost, and Rest Squares](../diagrams/rendered/05-threat-gain-cost-rest.svg)

## 4. Visualizing the Proof DAG in UI and CLI

- **CLI**: Run `make prove-threat` and `make proof-verify` to generate and verify 120+ tactical proof certificates under `artifacts/proofs/`.
- **Web UI**: In `Play & Inspect` ([ThreatProofPanel.tsx](../../web/src/components/ThreatProofPanel.tsx) and [ProofGraphSvg.tsx](../../web/src/components/ProofGraphSvg.tsx)), click `Analyze` to view W/D/L, PV line, and the interactive OR/AND proof DAG.
