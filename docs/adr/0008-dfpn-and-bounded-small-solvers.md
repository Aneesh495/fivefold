# ADR-0008: Depth-First Proof-Number Search (df-pn) and Bounded Small-Board Exact Solvers

## Status
Accepted

## Context
While VCF and VCT prove sharp threat sequences quickly, arbitrary bounded endgames (`5x5`, `7x7`) and non-forcing defensive positions require an AND/OR proof solver able to prove wins, losses, and draws under exact game-theoretic semantics.

## Decision
Implement depth-first proof-number search (`solve_dfpn` in `crates/fivefold-threat/src/dfpn.rs`) with Zobrist DAG transposition deduplication and threshold passing, alongside an independent full-width `solve_minimax_exact` (`crates/fivefold-search/src/minimax.rs`) and `BoundedEndgameDb` (`crates/fivefold-search/src/endgame_db.rs`). Require `solve_small_board_cross_checked` to cross-verify df-pn outcomes against independent pure minimax on bounded boards. Notice explicitly in profile policy limits that `5x5` cannot contain a 6-cell straight four, so forced wins on `5x5` must reach 4x4 or direct 5-in-a-row.

## Consequences
- Bounded small-board profiles have dual-solver verification (`df-pn` + pure `minimax`).
- Exact certificates from `solve_dfpn` pass the same `fivefold-verify` independent slow-oracle checker.
