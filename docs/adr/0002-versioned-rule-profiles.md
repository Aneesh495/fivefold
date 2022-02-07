# ADR-0002: Explicit Versioned Rule Profiles and Symmetric vs Asymmetric Contracts

## Status
Accepted

## Context
Gomoku variants share a grid and alternating stone placements yet differ critically in win length (`FiveOrMore` vs `ExactlyFive`), Black-only fouls (RIF Renju overline, 4x4, recursive 3x3), opening balancing (Swap2 vs Soosyrv-8), and board geometry (`15x15` vs `9x9`, `7x7`, `5x5`). Mixing rules implicitly behind boolean flags causes silent corruption when importing SGF/PSQ records or comparing search strength.

## Decision
Bind every `Board`, `GameState`, `FivefoldRecord`, `ProofCertificate`, and arena match to a versioned `RuleProfile` struct (`RuleProfileId`, `slug`, `version`, `board_size`, `win_rule_black`, `win_rule_white`, `black_forbidden`, `white_forbidden`, `opening_protocol`, and `policy_limits`). Missing profile or opening declarations during import fail fast with `CoreError::MissingOpeningPhase` or `CoreError::UnknownProfile`.

## Consequences
- Replays, compact `ff1:...` FEN strings, and proof certificates carry immutable rule bindings and reject profile swaps cleanly.
- Bounded small boards (`5x5`, `7x7`, `9x9`) remain isolated profiles rather than extrapolating small-board exact solves to `15x15`.
- External formats lacking metadata (`.psq` and bare `.sgf`) require explicit caller selection of a `RuleProfile`.
