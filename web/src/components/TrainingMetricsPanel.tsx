import React from 'react';
import type { CalibrationResponse } from '../types/api';

interface TrainingMetricsPanelProps {
  calibration: CalibrationResponse | null;
  loading: boolean;
  onRefreshCalibration: () => void;
}

export const TrainingMetricsPanel: React.FC<TrainingMetricsPanelProps> = ({
  calibration,
  loading,
  onRefreshCalibration,
}) => {
  return (
    <section className="card" data-testid="training-metrics-panel">
      <div className="card-header">
        <h3>Value Calibration & Classical Ablation</h3>
        <button
          type="button"
          className="btn btn-sm"
          disabled={loading}
          onClick={onRefreshCalibration}
          data-testid="refresh-calibration-btn"
        >
          {loading ? 'Evaluating...' : 'Compute Calibration'}
        </button>
      </div>

      {calibration ? (
        <div className="advice-box">
          <p className="mono-small">
            Model: {calibration.model_id} | SHA-256: {calibration.weights_sha256.slice(0, 16)}...
          </p>
          <p className="callout callout-info">
            Holdout Samples: {calibration.calibration.sample_count} | ECE:{' '}
            {calibration.calibration.expected_calibration_error.toFixed(4)} | Learned Brier:{' '}
            {calibration.calibration.learned_brier_score.toFixed(4)} vs Classical Brier:{' '}
            {calibration.calibration.classical_brier_score.toFixed(4)}
          </p>
          <p className="muted">{calibration.ablation.takeaway}</p>
          <div className="table-scroll">
            <table className="data-table">
              <thead>
                <tr>
                  <th>Bin</th>
                  <th>Count</th>
                  <th>Mean Pred</th>
                  <th>Mean Target</th>
                  <th>Gap</th>
                </tr>
              </thead>
              <tbody>
                {calibration.calibration.bins.map((bin, idx) => (
                  <tr key={idx}>
                    <td>
                      [{bin.bucket_min.toFixed(2)}, {bin.bucket_max.toFixed(2)}]
                    </td>
                    <td>{bin.count}</td>
                    <td>{bin.mean_pred.toFixed(3)}</td>
                    <td>{bin.mean_target.toFixed(3)}</td>
                    <td>{Math.abs(bin.mean_pred - bin.mean_target).toFixed(3)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      ) : (
        <p className="muted">
          Inspect Brier reliability bins and classical-vs-learned holdout policy ablation metrics.
        </p>
      )}
    </section>
  );
};
