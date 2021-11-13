import React from 'react';
import type { LiveBoardCompareResponse, RuleCounterexampleCase } from '../types/api';

interface ProfileComparisonPanelProps {
  liveCompare: LiveBoardCompareResponse | null;
  counterexamples: RuleCounterexampleCase[];
  onRefreshCompare: () => void;
  onLoadCounterexampleFen?: (cx: RuleCounterexampleCase) => void;
}

export const ProfileComparisonPanel: React.FC<ProfileComparisonPanelProps> = ({
  liveCompare,
  counterexamples,
  onRefreshCompare,
}) => {
  return (
    <div className="panel-stack" data-testid="profile-compare-panel">
      <section className="card">
        <div className="card-header">
          <h3>Live Cross-Profile Rule Audit</h3>
          <button type="button" className="btn btn-primary btn-sm" onClick={onRefreshCompare}>
            Refresh Audit
          </button>
        </div>

        {liveCompare ? (
          <div className="advice-box">
            {liveCompare.rif_opening_match && (
              <p className="callout callout-info">
                RIF Opening Match: <strong>{liveCompare.rif_opening_match.entry.code} {liveCompare.rif_opening_match.entry.name}</strong> ({liveCompare.rif_opening_match.entry.japanese_name}, {liveCompare.rif_opening_match.entry.family}) via {liveCompare.rif_opening_match.matched_symmetry}
              </p>
            )}
            <div className="candidate-list">
              <span className="mono-chip">
                Windows: {liveCompare.window_stats.total_five_windows} total |{' '}
                {liveCompare.window_stats.black_live_windows} Black live |{' '}
                {liveCompare.window_stats.white_live_windows} White live |{' '}
                {liveCompare.window_stats.dead_windows} dead
              </span>
              <span className="mono-chip">
                Renju Black Audit: {liveCompare.renju_audit.legal_moves}/{liveCompare.renju_audit.total_empty} legal |{' '}
                3x3={liveCompare.renju_audit.real_double_threes.length} |{' '}
                4x4={liveCompare.renju_audit.double_fours.length} |{' '}
                overline={liveCompare.renju_audit.overlines.length} |{' '}
                apparent-3x3={liveCompare.renju_audit.apparent_only_double_threes.length}
              </span>
              <span className="mono-chip">
                Shape: bridges {liveCompare.shape_metrics.own_bridges} vs {liveCompare.shape_metrics.opp_bridges} | foul-pressure={liveCompare.shape_metrics.black_forbidden_pressure_count}
              </span>
            </div>
            <p className="mono-small">FEN: {liveCompare.compact_fen}</p>
            {liveCompare.algebraic_history && (
              <p className="mono-small">Moves: {liveCompare.algebraic_history}</p>
            )}
          </div>
        ) : (
          <p className="muted">Click Refresh Audit to compare Freestyle, Exact-5, and RIF Renju on this board.</p>
        )}
      </section>

      <section className="card">
        <h3>Published Rule-Sensitive Counterexamples</h3>
        <div className="puzzle-list">
          {counterexamples.map((cx) => (
            <div key={cx.case_id} className="puzzle-item">
              <div className="puzzle-top">
                <strong>{cx.title}</strong>
                <span className="mono-chip">Attacker: {cx.attacker}</span>
              </div>
              <p className="muted">{cx.summary}</p>
              <div className="badge-row">
                <span className="mono-chip">Freestyle: {cx.freestyle_status.status}</span>
                <span className="mono-chip">Exact-5: {cx.exact5_status.status}</span>
                <span className="mono-chip">Renju: {cx.renju_status.status}</span>
              </div>
            </div>
          ))}
        </div>
      </section>
    </div>
  );
};
