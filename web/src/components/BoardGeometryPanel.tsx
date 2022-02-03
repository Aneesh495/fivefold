import React from 'react';
import type { RuleProfile, ServerTelemetrySnapshot } from '../types/api';

interface BoardGeometryPanelProps {
  serverTelemetry: ServerTelemetrySnapshot | null;
  profile: RuleProfile | null;
  onRefreshTelemetry: () => void;
}

export const BoardGeometryPanel: React.FC<BoardGeometryPanelProps> = ({
  serverTelemetry,
  profile,
  onRefreshTelemetry,
}) => {
  return (
    <section className="card" data-testid="server-telemetry-panel">
      <div className="card-header">
        <h3>Live Server Metrics &amp; Profile Invariants</h3>
        <button
          type="button"
          className="btn btn-sm"
          onClick={onRefreshTelemetry}
          data-testid="refresh-telemetry-btn"
        >
          Refresh Metrics
        </button>
      </div>

      {serverTelemetry ? (
        <div className="advice-box">
          <p className="mono-small">
            Active Sessions: {serverTelemetry.active_sessions} | Finished:{' '}
            {serverTelemetry.finished_sessions} | Total Plies:{' '}
            {serverTelemetry.total_plies_across_sessions}
          </p>
          <p className="mono-small">
            Profiles Registered: {serverTelemetry.profiles_registered} | Model:{' '}
            {serverTelemetry.loaded_model_id}
          </p>
          <p className="mono-small">
            Global Session W/D/L: Seat1 {serverTelemetry.session_wdl.player_one_wins} / Draw{' '}
            {serverTelemetry.session_wdl.draws} / Seat2{' '}
            {serverTelemetry.session_wdl.player_two_wins}
          </p>
        </div>
      ) : (
        <p className="muted">
          {profile
            ? `Active Profile: ${profile.display_name} (${profile.board_size}x${profile.board_size}, ${profile.opening_protocol})`
            : 'Refresh to inspect active session counts and fairness statistics.'}
        </p>
      )}
    </section>
  );
};
