import React, { useState } from 'react';
import type { EvalBreakdown, SwapAdvisorResponse } from '../types/api';

interface EvaluationTelemetryPanelProps {
  classicalEval: EvalBreakdown | null;
  swapAdvisor: SwapAdvisorResponse | null;
  onRefreshSwapEval: () => void;
  onLoadFen: (fen: string) => Promise<void>;
  fenError: string | null;
}

export const EvaluationTelemetryPanel: React.FC<EvaluationTelemetryPanelProps> = ({
  classicalEval,
  swapAdvisor,
  onRefreshSwapEval,
  onLoadFen,
  fenError,
}) => {
  const [fenInput, setFenInput] = useState('');

  return (
    <div className="panel-stack" data-testid="eval-telemetry-panel">
      {classicalEval && (
        <section className="card">
          <h3>Static Evaluation Breakdown</h3>
          <div className="candidate-list">
            <span className="mono-chip">Total: {classicalEval.total_cp} cp</span>
            <span className="mono-chip">Own Patterns: +{classicalEval.own_pattern_cp}</span>
            <span className="mono-chip">Opp Patterns: -{classicalEval.opp_pattern_cp}</span>
            <span className="mono-chip">Synergy: {classicalEval.synergy_cp}</span>
            <span className="mono-chip">Positional: {classicalEval.positional_cp}</span>
          </div>
        </section>
      )}

      <section className="card">
        <div className="card-header">
          <h3>Opening Swap & 5th-Move Advisor</h3>
          <button type="button" className="btn btn-secondary btn-sm" onClick={onRefreshSwapEval}>
            Evaluate Opening
          </button>
        </div>
        {swapAdvisor?.swap_report ? (
          <div className="advice-box">
            <p className="advice-summary">
              Recommended: <strong>{swapAdvisor.swap_report.recommended_decision}</strong> (White{' '}
              {swapAdvisor.swap_report.white_score_cp} cp / Black {swapAdvisor.swap_report.black_score_cp} cp)
            </p>
            <p className="muted">{swapAdvisor.swap_report.rationale}</p>
          </div>
        ) : swapAdvisor && swapAdvisor.soosyrv_proposals.length > 0 ? (
          <div className="candidate-list">
            {swapAdvisor.soosyrv_proposals.map((p) => (
              <span key={p.algebraic} className="mono-chip">
                {p.algebraic}: {p.score_for_black_cp} cp (orbit {p.canonical_key_prefix})
              </span>
            ))}
          </div>
        ) : (
          <p className="muted">Available during Swap2 or Soosyrv-8 decision/proposal phases.</p>
        )}
      </section>

      <section className="card">
        <h3>Load Compact Fivefold FEN</h3>
        <div className="import-form">
          <input
            type="text"
            placeholder="ff1:freestyle:normal:p1:X:..."
            value={fenInput}
            onChange={(e) => setFenInput(e.target.value)}
            className="fen-input"
          />
          <button
            type="button"
            className="btn btn-primary btn-sm"
            disabled={!fenInput.trim()}
            onClick={() => void onLoadFen(fenInput.trim())}
          >
            Load FEN Position
          </button>
          {fenError && <p className="callout callout-error">{fenError}</p>}
        </div>
      </section>
    </div>
  );
};
