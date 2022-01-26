import React from 'react';
import type { SpatialAndHeatmapResponse } from '../types/api';

interface ThreatHeatmapPanelProps {
  data: SpatialAndHeatmapResponse | null;
  loading: boolean;
  onRefresh: () => void;
}

export const ThreatHeatmapPanel: React.FC<ThreatHeatmapPanelProps> = ({
  data,
  loading,
  onRefresh,
}) => {
  return (
    <section className="card" data-testid="threat-heatmap-panel">
      <div className="card-header">
        <h3>Spatial Field, Threat Heatmap &amp; PUCT Guide</h3>
        <button
          type="button"
          className="btn btn-sm btn-primary"
          disabled={loading}
          onClick={onRefresh}
          data-testid="refresh-heatmap-btn"
        >
          {loading ? 'Scanning...' : 'Scan Heatmap & PUCT'}
        </button>
      </div>

      {data ? (
        <div className="advice-box">
          <p className="callout callout-info">
            EvalV2 Net: {data.eval_v2.score_for_to_move_cp} cp (Bridges:{' '}
            {data.eval_v2.connectivity_bridge_cp}, Fork Cells:{' '}
            {data.eval_v2.own_fork_threats}/{data.eval_v2.opp_fork_threats}) | Gomocup Wire:{' '}
            <code>{data.gomocup_suggested_wire}</code>
          </p>
          <p className="mono-small">
            Clusters (B/W): {data.spatial.black_clusters.length}/{data.spatial.white_clusters.length} | Frontier:{' '}
            {data.spatial.black_frontier.length}/{data.spatial.white_frontier.length} | Defense Survivals:{' '}
            {data.defense_suite.surviving_moves.length}/{data.defense_suite.entries.length}
          </p>

          {data.heatmap.hot_squares.length > 0 && (
            <div className="sub-section">
              <h4>Hottest Board Intersections</h4>
              <div className="candidate-list">
                {data.heatmap.hot_squares.slice(0, 8).map((cell) => (
                  <span key={cell.algebraic} className="mono-chip">
                    {cell.algebraic}: B={cell.black_potential} W={cell.white_potential}
                    {cell.black_forbidden ? ' [FORB]' : ''}
                  </span>
                ))}
              </div>
            </div>
          )}

          {data.puct.children.length > 0 && (
            <div className="sub-section">
              <h4>PUCT Visit Distribution ({data.puct.total_simulations} sims)</h4>
              <div className="candidate-list">
                {data.puct.children.slice(0, 6).map((ch) => (
                  <span key={ch.algebraic} className="mono-chip">
                    {ch.algebraic}: {ch.visits}v (q={ch.mean_value.toFixed(2)}, p={ch.prior.toFixed(2)})
                  </span>
                ))}
              </div>
            </div>
          )}
        </div>
      ) : (
        <p className="muted">
          Compute connected stone clusters, tactical threat heatmaps, tactical-v2 bridges, PUCT simulations, and
          Gomocup wire output on the current board.
        </p>
      )}
    </section>
  );
};
