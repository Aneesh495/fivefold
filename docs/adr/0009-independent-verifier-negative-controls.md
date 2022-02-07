# ADR-0009: Independent Verification Isolate and Mandatory Semantic Negative Controls

## Status
Accepted

## Context
Self-verification inside the same search crate risks sharing helper bugs between prover and checker. Moreover, structural-only manifest checks can miss bugs where semantic verification accidentally accepts altered defense sets or fabricated terminal leaves.

## Decision
Isolate `fivefold-verify` cleanly from `fivefold-search` and `fivefold-eval`. Implement `verify_proof_certificate` (`crates/fivefold-verify/src/proof_checker.rs`) using `SlowBoardOracle` and `Board::for_profile` directly to verify:
- SHA-256 certificate digest,
- root stones, board size, and profile match,
- exact terminal 5-in-a-row or legal Renju foul at `TerminalWin`/`TerminalLoss` leaves (`FalseTerminal` check),
- non-empty legal defense set completeness on every `AndNode` (`IncompleteDefenseCoverage`), and
- prohibition of `HeuristicCutoff` inside claimed proved statuses (`GuessedOrUnprovedClaim`).

Execute 6 live semantic negative controls (`crates/fivefold-verify/src/negative_controls.rs`) that mutate a real accepted bundle, recompute valid SHA-256 digests in `manifest.json` so file integrity passes, and invoke `verify_bundle_directory` to assert strict semantic rejection with explicit failure codes.

## Consequences
- Verifier regressions or permissive checks fail immediately during `make verify`.
- Passing acceptance requires both valid proofs and passing all semantic negative controls.
