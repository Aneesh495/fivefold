import React from 'react';
import type { CalibrationResponse, EloComparisonReport } from '../types/api';

interface MatchTelemetryChartsProps {
  eloRows: EloComparisonReport[];
  calibration: CalibrationResponse | null;
}

export const MatchTelemetryCharts: React.FC<MatchTelemetryChartsProps> = ({
  eloRows,
  calibration,
}) => {
  const maxAbsElo = Math.max(
    60,
    ...eloRows.map((r) => Math.abs(r.elo_diff_learned_minus_classical) + r.elo_95ci_halfwidth),
  );

  return (
    <section className="card" data-testid="telemetry-charts-panel">
      <h3>Interactive Elo &amp; Calibration Telemetry Visuals</h3>
      {eloRows.length > 0 ? (
        <svg viewBox="0 0 460 150" className="proof-dag-svg" aria-label="Elo comparison chart">
          <line x1="230" y1="10" x2="230" y2="140" stroke="#9f988c" strokeDasharray="3,3" />
          {eloRows.slice(0, 5).map((row, idx) => {
            const y = 20 + idx * 24;
            const norm = (row.elo_diff_learned_minus_classical / maxAbsElo) * 160;
            const x = norm >= 0 ? 230 : 230 + norm;
            const w = Math.max(4, Math.abs(norm));
            const color = row.elo_diff_learned_minus_classical >= 0 ? '#1d6f42' : '#a82424';
            return (
              <g key={row.profile_slug}>
                <text x="8" y={y + 11} fontSize="10" fill="#2c2924">
                  {row.profile_slug.slice(0, 14)}
                </text>
                <rect x={x} y={y} width={w} height="14" rx="3" fill={color} opacity="0.82" />
                <text x="398" y={y + 11} fontSize="10" fill="#2c2924">
                  {row.elo_diff_learned_minus_classical >= 0 ? '+' : ''}
                  {row.elo_diff_learned_minus_classical.toFixed(0)}
                </text>
              </g>
            );
          })}
        </svg>
      ) : (
        <p className="muted">Run an Arena Quick-Match to plot per-profile Elo difference bars with 95% CIs.</p>
      )}

      {calibration && calibration.calibration.bins.length > 0 && (
        <svg viewBox="0 0 460 120" className="proof-dag-svg" aria-label="Calibration curve">
          <line x1="40" y1="105" x2="430" y2="15" stroke="#b9b0a2" strokeDasharray="4,4" />
          {calibration.calibration.bins.map((b, i) => {
            const x = 40 + ((b.mean_pred + 1) / 2) * 390;
            const y = 105 - ((b.mean_target + 1) / 2) * 90;
            return (
              <circle
                key={i}
                cx={Math.max(40, Math.min(430, x))}
                cy={Math.max(15, Math.min(105, y))}
                r="5"
                fill="#1f5b8f"
              />
            );
          })}
        </svg>
      )}
    </section>
  );
};
