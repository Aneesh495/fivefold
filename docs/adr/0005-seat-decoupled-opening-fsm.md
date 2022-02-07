# ADR-0005: Seat Identity Decoupling for Swap2 and Soosyrv-8 Opening State Machines

## Status
Accepted

## Context
In standard Gomoku Swap2 and RIF Renju Soosyrv-8, players place stones first and negotiate color ownership afterward (`TakeBlack`, `TakeWhite`, or extending with 2 more stones / proposing up to 8 candidate 5th moves). Equating `PlayerOne == Black` breaks scoring, UI turn ownership, undo, and tournament fairness tracking across color swaps.

## Decision
Explicitly separate `Seat` (`PlayerOne` vs `PlayerTwo`) from `Color` (`Black` vs `White`) inside `GameState` (`crates/fivefold-core/src/opening.rs`). Track `black_seat`, `white_seat`, `active_seat`, `to_move_color`, and `proposed_fifth_moves`, recording a complete pre-action `HistoryEntry` snapshot for every action so `undo()` reverses color swaps and multi-stone opening steps without loss. Validate Soosyrv-8 5th-move proposals against D4 symmetry using `validate_soosyrv_proposals_distinct`.

## Consequences
- Both humans and arena bots win/lose by `Seat` fairness (`player_one_wins` vs `player_two_wins`) independently of final `Black`/`White` color attribution.
- Zobrist hashing (`ZOBRIST.hash_state`) incorporates opening phase, `black_seat == Seat::PlayerTwo`, and proposed 5th moves so transposition lookups remain exact across opening phases.
