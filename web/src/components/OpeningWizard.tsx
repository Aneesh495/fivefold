import React from 'react';
import type { Action, Coord, GameSnapshot, SwapDecision } from '../types/api';

interface OpeningWizardProps {
  snapshot: GameSnapshot;
  draftFifthMoves: Coord[];
  onAction: (action: Action) => void;
  onClearDraftFifth: () => void;
  disabled?: boolean;
}

export const OpeningWizard: React.FC<OpeningWizardProps> = ({
  snapshot,
  draftFifthMoves,
  onAction,
  onClearDraftFifth,
  disabled = false,
}) => {
  const phase = snapshot.phase.phase;
  const n = snapshot.board_size;

  const toAlg = (c: Coord) => `${String.fromCharCode(65 + c.col)}${n - c.row}`;

  const renderSwapButtons = (allowPlaceTwo: boolean) => (
    <div className="opening-actions">
      <button
        type="button"
        className="btn btn-primary"
        disabled={disabled}
        data-testid="swap-take-black"
        onClick={() => onAction({ type: 'swap_choice', decision: 'take_black' as SwapDecision })}
      >
        Take Black
      </button>
      <button
        type="button"
        className="btn btn-secondary"
        disabled={disabled}
        data-testid="swap-take-white"
        onClick={() => onAction({ type: 'swap_choice', decision: 'take_white' as SwapDecision })}
      >
        Take White
      </button>
      {allowPlaceTwo && (
        <button
          type="button"
          className="btn btn-accent"
          disabled={disabled}
          data-testid="swap-place-two"
          onClick={() => onAction({ type: 'swap_choice', decision: 'place_two_more' as SwapDecision })}
        >
          Place 2 More Stones
        </button>
      )}
    </div>
  );

  const isOpeningPhase = phase !== 'normal_play' && phase !== 'finished';

  return (
    <div className={`opening-banner ${isOpeningPhase ? 'opening-active' : ''}`} data-testid="opening-banner">
      <div className="opening-meta">
        <span className="phase-pill">{snapshot.phase_label}</span>
        <span className="seat-map">
          Black: <strong>{snapshot.black_seat === 'player_one' ? 'Seat 1' : 'Seat 2'}</strong> | White:{' '}
          <strong>{snapshot.white_seat === 'player_one' ? 'Seat 1' : 'Seat 2'}</strong> | Active:{' '}
          <strong>{snapshot.active_seat === 'player_one' ? 'Seat 1' : 'Seat 2'}</strong>
          {snapshot.to_move_color ? ` (${snapshot.to_move_color})` : ' (Choice)'}
        </span>
      </div>

      {phase === 'swap2_first_choice' && (
        <div className="opening-prompt">
          <p>Seat 2 may choose Black, choose White, or place 2 additional stones (White #4 and Black #5).</p>
          {renderSwapButtons(true)}
        </div>
      )}

      {(phase === 'swap2_second_choice' || phase === 'soosyrv_swap1' || phase === 'soosyrv_swap2') && (
        <div className="opening-prompt">
          <p>Choose which color seat will own before play continues.</p>
          {renderSwapButtons(false)}
        </div>
      )}

      {phase === 'soosyrv_propose5' && (
        <div className="opening-prompt">
          <p>
            Click 1 to 8 legal empty squares on the board to propose 5th-move candidates (selected:{' '}
            {draftFifthMoves.map(toAlg).join(', ') || 'none'}).
          </p>
          <div className="opening-actions">
            <button
              type="button"
              className="btn btn-primary"
              disabled={disabled || draftFifthMoves.length === 0}
              onClick={() => onAction({ type: 'propose_fifth_moves', candidates: draftFifthMoves })}
            >
              Submit {draftFifthMoves.length} Proposal{draftFifthMoves.length === 1 ? '' : 's'}
            </button>
            <button
              type="button"
              className="btn btn-ghost"
              disabled={disabled || draftFifthMoves.length === 0}
              onClick={onClearDraftFifth}
            >
              Clear Proposals
            </button>
          </div>
        </div>
      )}

      {phase === 'soosyrv_choose5' && (
        <div className="opening-prompt">
          <p>White selects one proposed 5th-move square:</p>
          <div className="opening-actions">
            {snapshot.proposed_fifth_moves.map((c) => (
              <button
                key={`${c.row}-${c.col}`}
                type="button"
                className="btn btn-primary"
                disabled={disabled}
                onClick={() => onAction({ type: 'select_fifth_move', coord: c })}
              >
                Select {toAlg(c)}
              </button>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
