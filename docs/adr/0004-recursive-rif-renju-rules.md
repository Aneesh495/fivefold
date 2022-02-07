# ADR-0004: Recursive RIF Renju Foul Detection with Exact-Five Precedence Override

## Status
Accepted

## Context
Naive Renju checkers treat any crossing open-three shape as a forbidden `3x3` and classify straight-fours by local 4-stone contiguity alone. Under official RIF Renju rules:
- A move forming an exact `5` (`contiguous_run == 5`) on any axis wins immediately, overriding simultaneous `4x4`, `3x3`, or `overline` shapes on other axes.
- An apparent open three is only a *real* three if at least one straight-four promotion square along that axis is itself legal and forms a true straight-four (`both outer ends empty, neither outer+1 friendly`, verified identically for both `coord` and the promotion square `q`).

## Decision
Implement mutually recursive promotion validation in `crates/fivefold-core/src/renju.rs` (`evaluate_black_move_renju`) capped at recursion depth 64, returning full `RenjuEvaluation` witness data (`overline_axes`, `four_axes`, `real_open_three_axes`, `apparent_only_three_axes`, `rejected_three_promotions`, `win_precedence_override`). Enforce exact matching against `SlowBoardOracle::black_foul_slow` and `builtin_renju_curriculum()`.

## Consequences
- UI hover inspection and practice rejection banners can pinpoint exact witness axes and explain why an apparent 3x3 is legal or illegal.
- Search and threat solvers invoke `evaluate_black_move_renju` strictly on empty candidate squares, eliminating illegal Black 3x3/4x4/overline paths inside proofs.
