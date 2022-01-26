import React from 'react';
import type { RenjuCurriculumCase } from '../types/api';

interface RenjuCurriculumPanelProps {
  cases: RenjuCurriculumCase[];
  onLoadCase: (tc: RenjuCurriculumCase) => void;
}

export const RenjuCurriculumPanel: React.FC<RenjuCurriculumPanelProps> = ({ cases, onLoadCase }) => {
  return (
    <section className="card" data-testid="renju-curriculum-panel">
      <h3>RIF Renju Rule Edge-Case Curriculum ({cases.length} Verified Scenarios)</h3>
      <div className="puzzle-list">
        {cases.slice(0, 12).map((tc) => (
          <button
            key={tc.id}
            type="button"
            className="puzzle-item"
            onClick={() => onLoadCase(tc)}
          >
            <div className="puzzle-top">
              <strong>{tc.title}</strong>
              <span className="mono-chip">
                {tc.expected_black_legal
                  ? tc.expected_win_precedence_override
                    ? 'Exact-5 Override'
                    : 'Legal'
                  : `Foul: ${tc.expected_foul ?? 'forbidden'}`}
              </span>
            </div>
            <p className="muted">{tc.rule_citation}</p>
          </button>
        ))}
      </div>
    </section>
  );
};
