# Walkthrough 01: Swap2 End-to-End Opening, Play, and Lossless Undo

This walkthrough traces a complete `standard-swap2` game from opening state initialization through `PlaceTwoMore`, color selection, search evaluation, and lossless `undo()`, connecting source modules across `fivefold-core`, `fivefold-search`, and `fivefold-server`.

## 1. Profile and State Initialization

- **Profile lookup**: `RuleProfileId::StandardSwap2` resolves to a 15x15 board with `WinCondition::ExactFive` and `OpeningProtocol::Swap2` ([profile.rs](../../crates/fivefold-core/src/profile.rs)).
- **State creation**: `GameState::new(profile)` initializes `Board`, seat ownership (`Seat::First`, `Seat::Second`), and `OpeningPhase::Swap2OpenPlacing { stones_placed: 0 }` ([opening.rs](../../crates/fivefold-core/src/opening.rs)).

![Swap2 State Machine](../diagrams/rendered/02-swap2-state-machine.svg)

## 2. Placing Stones 1 to 3 and Triggering `PlaceTwoMore`

1. **First three stones**: `GameState::apply_action` handles `Action::Place(coord)` for Seat 1:
   - Ply 1 places `Color::Black`.
   - Ply 2 places `Color::White`.
   - Ply 3 places `Color::Black` and transitions the state machine to `OpeningPhase::Swap2FirstChoice`.
2. **Seat 2 expansion**: Seat 2 submits `Action::SwapChoice(SwapDecision::PlaceTwoMore)`, advancing `OpeningPhase` to `Swap2ExtraWhite` (stone 4 White) then `Swap2ExtraBlack` (stone 5 Black), then `Swap2SecondChoice`.
3. **Final side choice**: Seat 1 chooses `Action::SwapChoice(SwapDecision::TakeWhite)` (or `TakeBlack`), locking `seat_color` bindings and transitioning into `OpeningPhase::MainGame` with White to move if Black already holds 3 stones and White holds 2.

## 3. Search Evaluation During Swap2 Choices

In `crates/fivefold-search/src/swap_evaluator.rs`, the engine evaluates all three `SwapDecision` options cleanly:
- `StaySecond` vs `SwapToBlack` uses PVS evaluation at current depth.
- `PlaceTwoMore` evaluates paired White-4 + Black-5 candidate proposals against the radius-6 candidate cache (`board.rs`).
- Every move keeps exact Zobrist root identity synced between `Board` and `GameState`.

## 4. Lossless Undo Across Opening Boundaries

Calling `GameState::undo()` pops an explicit undo record from `history_frames` ([opening.rs](../../crates/fivefold-core/src/opening.rs)), restoring:
- Exact stone removals on `Board` and the radius-6 cache
- Previous `OpeningPhase` (`MainGame` back to `Swap2SecondChoice`, `Swap2ExtraBlack`, `Swap2FirstChoice`, or `Swap2OpenPlacing`)
- Seat-to-color bindings and terminal flags

## 5. Browser Verification Steps

1. Start the server: `./target/release/fivefold-cli serve --addr 127.0.0.1:8787 --web-dist web/dist`.
2. Select profile `standard-swap2` and click `New Game` in [App.tsx](../../web/src/App.tsx).
3. Place stones 1 to 3 via clicks on `BoardGrid`, observe [OpeningWizard.tsx](../../web/src/components/OpeningWizard.tsx) display `Swap2FirstChoice`, click `Place 2 More`, place stones 4 and 5, pick a color, then press `Undo` (`U` shortcut or button) and observe phase and stone count revert cleanly.
