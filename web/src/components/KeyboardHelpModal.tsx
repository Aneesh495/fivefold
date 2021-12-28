import React, { useEffect } from 'react';

interface KeyboardHelpModalProps {
  open: boolean;
  onClose: () => void;
}

export const KeyboardHelpModal: React.FC<KeyboardHelpModalProps> = ({ open, onClose }) => {
  useEffect(() => {
    if (!open) return;
    const handler = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        onClose();
      }
    };
    window.addEventListener('keydown', handler);
    return () => window.removeEventListener('keydown', handler);
  }, [open, onClose]);

  if (!open) {
    return null;
  }

  return (
    <div
      className="modal-backdrop"
      role="dialog"
      aria-modal="true"
      aria-label="Controls and Rules Guide"
      data-testid="help-modal"
      onClick={onClose}
    >
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="card-header">
          <h3>Fivefold Controls & Tournament Rules Guide</h3>
          <button
            type="button"
            className="btn btn-sm"
            onClick={onClose}
            data-testid="close-help-btn"
          >
            Close (Esc)
          </button>
        </div>
        <div className="sub-section">
          <h4>Keyboard Navigation</h4>
          <ul className="detail-list">
            <li>Arrow Keys: Move board cursor across intersections without scrolling the viewport.</li>
            <li>Enter or Space: Place a stone at the cursor, or inspect square legality when Inspect Mode is toggled.</li>
            <li>U: Undo last ply cleanly across Swap2 / Soosyrv-8 opening phases.</li>
            <li>A: Trigger VCF / VCT / df-pn tactical proof analysis on the current board.</li>
            <li>B: Ask the active engine bot to compute and play a move.</li>
          </ul>
        </div>
        <div className="sub-section">
          <h4>Core Tournament Profiles</h4>
          <ul className="detail-list">
            <li>
              <strong>Standard Swap2</strong>: Exact-5 wins for both colors; Seat 1 places 3 stones (B, W, B),
              Seat 2 takes Black, swaps to White, or places 2 more stones letting Seat 1 choose final color.
            </li>
            <li>
              <strong>RIF Renju &amp; Soosyrv-8</strong>: Black loses if playing overline (6+), 4x4, or recursive real
              3x3 unless simultaneously forming an exact 5-in-a-row. White wins on 5 or more.
            </li>
            <li>
              <strong>Freestyle</strong>: Symmetric 15x15 where 5 or more in a row wins with no opening restrictions.
            </li>
          </ul>
        </div>
      </div>
    </div>
  );
};
