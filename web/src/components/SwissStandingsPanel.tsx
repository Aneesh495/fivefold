import React from 'react';
import type { SwissTournamentReport } from '../types/api';

interface SwissStandingsPanelProps {
  report: SwissTournamentReport | null;
  running: boolean;
  onRunSwiss: (rounds: number) => void;
}

export const SwissStandingsPanel: React.FC<SwissStandingsPanelProps> = ({
  report,
  running,
  onRunSwiss,
}) => {
  return (
    <section className="card" data-testid="swiss-standings-panel">
      <div className="card-header">
        <h3>Multi-Engine Swiss Tournament</h3>
        <button
          type="button"
          className="btn btn-sm btn-primary"
          disabled={running}
          onClick={() => onRunSwiss(3)}
          data-testid="run-swiss-btn"
        >
          {running ? 'Pairing...' : 'Run 3-Round Swiss'}
        </button>
      </div>

      {report ? (
        <div className="advice-box">
          <p className="mono-small">
            Profile: {report.profile_slug} | Rounds: {report.rounds} | Games Played:{' '}
            {report.games_played}
          </p>
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>#</th>
                  <th>Engine</th>
                  <th>Pts</th>
                  <th>W/D/L</th>
                  <th>Buchholz</th>
                  <th>SB</th>
                </tr>
              </thead>
              <tbody>
                {report.standings.map((row) => (
                  <tr key={row.competitor_id}>
                    <td>{row.rank}</td>
                    <td>{row.display_name}</td>
                    <td>{(row.points_x2 / 2).toFixed(1)}</td>
                    <td>
                      {row.wins}/{row.draws}/{row.losses}
                    </td>
                    <td>{(row.buchholz_x2 / 2).toFixed(1)}</td>
                    <td>{(row.sonneborn_berger_x4 / 4).toFixed(2)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      ) : (
        <p className="muted">
          Pair Classical Alpha-Beta, Learned Policy+Value, and PUCT agents with Buchholz &amp;
          Sonneborn-Berger tiebreakers.
        </p>
      )}
    </section>
  );
};
