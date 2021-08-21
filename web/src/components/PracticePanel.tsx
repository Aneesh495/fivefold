import React from 'react';
import type { PracticePuzzle } from '../types/api';

interface PracticePanelProps {
  puzzles: PracticePuzzle[];
  activePuzzleId: string | null;
  onSelectPuzzle: (p: PracticePuzzle) => void;
}

export const PracticePanel: React.FC<PracticePanelProps> = ({
  puzzles,
  activePuzzleId,
  onSelectPuzzle,
}) => {
  return (
    <section className="card" data-testid="practice-panel">
      <h3>Player Practice & Rule-Sensitive Drills</h3>
      <p className="muted">
        Load a curated puzzle to test RIF Renju recursive double-three, win precedence, foul defense traps,
        or exact small-board solving.
      </p>
      <div className="puzzle-list">
        {puzzles.map((pz) => (
          <button
            key={pz.puzzle_id}
            type="button"
            data-testid={`puzzle-btn-${pz.puzzle_id}`}
            className={`puzzle-item ${activePuzzleId === pz.puzzle_id ? 'active' : ''}`}
            onClick={() => onSelectPuzzle(pz)}
          >
            <div className="puzzle-top">
              <strong>{pz.title}</strong>
              <span className="mono-chip">{pz.profile_slug}</span>
            </div>
            <p className="muted">{pz.description}</p>
          </button>
        ))}
      </div>
    </section>
  );
};
