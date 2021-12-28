import React from 'react';
import type { QuickMatchResponse } from '../types/api';

interface ArenaStatsPanelProps {
  quickMatch: QuickMatchResponse | null;
  running: boolean;
  onRunQuickMatch: (games: number) => void;
}

export const ArenaStatsPanel: React.FC<ArenaStatsPanelProps> = ({
  quickMatch,
  running,
  onRunQuickMatch,
}) => {
  const overallElo =
    quickMatch && quickMatch.rollup.elo_rows.length > 0
      ? quickMatch.rollup.elo_rows[quickMatch.rollup.elo_rows.length - 1]
      : null;

  return (
    <section className="card" data-testid="arena-stats-panel">
      <div className="card-header">
        <h3>Side-Swapped Arena Quick-Match</h3>
        <div className="btn-row">
          <button
            type="button"
            className="btn btn-primary btn-sm"
            disabled={running}
            onClick={() => onRunQuickMatch(8)}
            data-testid="run-quick-match-btn"
          >
            {running ? 'Running...' : 'Run 8-Game Match'}
          </button>
          <button
            type="button"
            className="btn btn-sm"
            disabled={running}
            onClick={() => onRunQuickMatch(24)}
          >
            Run 24 Games
          </button>
        </div>
      </div>

      {quickMatch && overallElo ? (
        <div className="advice-box">
          <p className="callout callout-info">
            Completed {quickMatch.summary.games_completed}/{quickMatch.summary.games_attempted} games in{' '}
            {quickMatch.elapsed_ms} ms | Learned vs Classical: {overallElo.learned_wins}W /{' '}
            {overallElo.draws}D / {overallElo.classical_wins}L ({(overallElo.learned_score_rate * 100).toFixed(1)}%,
            Delta Elo {overallElo.elo_diff_learned_minus_classical >= 0 ? '+' : ''}
            {overallElo.elo_diff_learned_minus_classical.toFixed(1)} +/-{' '}
            {overallElo.elo_95ci_halfwidth.toFixed(1)})
          </p>
          <p className="mono-small">
            Illegal Move Violations: {quickMatch.summary.illegal_moves_observed} | Timeouts:{' '}
            {quickMatch.summary.timeouts_observed}
          </p>
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Profile</th>
                  <th>Games</th>
                  <th>Learned W</th>
                  <th>Draws</th>
                  <th>Classical W</th>
                  <th>Avg Plies</th>
                </tr>
              </thead>
              <tbody>
                {quickMatch.summary.per_profile.map((row) => (
                  <tr key={row.profile_slug}>
                    <td>{row.profile_slug}</td>
                    <td>{row.games}</td>
                    <td>{row.learned_wins}</td>
                    <td>{row.draws}</td>
                    <td>{row.classical_wins}</td>
                    <td>{row.avg_plies.toFixed(1)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      ) : (
        <p className="muted">
          Launch a paired, side-swapped match batch across Freestyle, Swap2, and RIF Renju profiles to inspect live
          Elo estimates and move-legality counts.
        </p>
      )}
    </section>
  );
};
