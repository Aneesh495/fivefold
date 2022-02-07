# ADR-0010: ML Scope Containment (Move Ordering & Soft Blending Only)

## Status
Accepted

## Context
Learned policy/value networks can strengthen move ordering in midgame Swap2/Renju positions and aid swap-balance scoring, yet neural outputs are statistical approximations that must never invent illegal moves, certify game-theoretic wins, or discard forced tactical threats.

## Decision
Implement a pure-Rust `PolicyValueNet` (`crates/fivefold-eval/src/model.rs`) plus `TD(lambda)` fine-tuning (`td_learner.rs`) and canonical JSON checkpoint verification (`checkpoint_store.rs`), strictly constrained to:
1. Ranking legal candidate moves inside `alphabeta.rs` and guiding priors in `mcts_pu.rs`.
2. Blending softly (`LearnedBlended` with classical pattern evaluation) at quiescence leaves and Swap2 opening evaluations.
3. Split strictly by whole `game_id` (`check_split_leakage`) across 3 independent random seeds (`run_three_seed_training_campaign`) with locked holdout metrics and Brier reliability calibration (`calibration.rs`).

`PolicyValueNet` is never imported by `fivefold-threat` proof solvers or `fivefold-verify`.

## Consequences
- Classical search and independent proofs remain 100% sound even if learned weights are swapped or degraded.
- 3-seed self-play arena tests directly quantify learned vs classical delta-Elo under fixed node and time limits.
