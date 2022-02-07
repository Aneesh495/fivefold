# ADR-0003: Dual-Representation Board Engine (Bitmasks + Radius-6 LineWindow Cache vs SlowBoardOracle)

## Status
Accepted

## Context
Fast tactical search needs O(1) pattern classification per empty cell across 4 axes, whereas proof verification and Renju edge-case auditing prioritize crystal-clear, obviously correct board scanning free of bit-twiddling or incremental cache staleness bugs.

## Decision
Maintain two independent implementations inside `fivefold-core`:
1. `Board` (`crates/fivefold-core/src/board.rs`): stores occupancy arrays, 4-axis bitmasks (`rows`, `cols`, `diag_down`, `diag_up`), and per-cell `CellPatternSummary` caches refreshed incrementally over radius `[-6..=+6]` along all four axes after every `place_stone`/`remove_stone`.
2. `SlowBoardOracle` (`crates/fivefold-core/src/oracle.rs`): inspects the raw `cells` vector directly without bitmasks or caches.

During fuzzing (`core_rules_tests.rs`) and differential checks (`oracle_differential.rs`), every incremental cache entry, win check, and Renju foul check is cross-validated against `SlowBoardOracle` and fresh board reconstruction.

## Consequences
- Subtle off-by-one cache radius bugs (for example, straight-four patterns reaching step 6) are caught immediately by fuzzing against the slow oracle.
- Independent verification in `fivefold-verify` uses `SlowBoardOracle` directly, preventing shared-bug blind spots.
