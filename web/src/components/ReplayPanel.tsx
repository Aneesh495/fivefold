import React, { useState } from 'react';
import type { FivefoldRecord, ReplayResponse, RuleProfile } from '../types/api';

interface ReplayPanelProps {
  profiles: RuleProfile[];
  samples: FivefoldRecord[];
  activeReplay: ReplayResponse | null;
  replayPly: number;
  onReplayLoaded: (r: ReplayResponse) => void;
  onStepChange: (ply: number) => void;
  onImport: (format: string, content: string, profileSlug?: string) => Promise<void>;
  importError: string | null;
}

export const ReplayPanel: React.FC<ReplayPanelProps> = ({
  profiles,
  samples,
  activeReplay,
  replayPly,
  onStepChange,
  onImport,
  importError,
}) => {
  const [format, setFormat] = useState<'json' | 'sgf' | 'psq'>('json');
  const [profileSlug, setProfileSlug] = useState<string>('freestyle');
  const [rawText, setRawText] = useState<string>('');

  const curStep = activeReplay?.steps[replayPly];

  return (
    <div className="panel-stack" data-testid="replay-panel">
      <section className="card">
        <h3>Sample & Imported Game Replay</h3>
        <div className="sample-row">
          {samples.map((s) => (
            <button
              key={s.record_id}
              type="button"
              className="btn btn-secondary btn-sm"
              onClick={() => onImport('json', JSON.stringify(s, null, 2), s.profile_slug)}
            >
              Load: {s.record_id} ({s.profile_slug})
            </button>
          ))}
        </div>

        <div className="import-form">
          <div className="form-row">
            <label>
              Format:
              <select value={format} onChange={(e) => setFormat(e.target.value as 'json' | 'sgf' | 'psq')}>
                <option value="json">Fivefold JSON</option>
                <option value="sgf">SGF</option>
                <option value="psq">Gomocup PSQ</option>
              </select>
            </label>
            <label>
              Profile (required for PSQ / untagged SGF):
              <select value={profileSlug} onChange={(e) => setProfileSlug(e.target.value)}>
                <option value="">(Infer from record)</option>
                {profiles.map((p) => (
                  <option key={p.slug} value={p.slug}>
                    {p.slug}
                  </option>
                ))}
              </select>
            </label>
          </div>
          <textarea
            rows={4}
            placeholder="Paste Fivefold JSON, SGF, or PSQ record..."
            value={rawText}
            onChange={(e) => setRawText(e.target.value)}
            data-testid="replay-import-textarea"
          />
          <button
            type="button"
            className="btn btn-primary btn-sm"
            data-testid="replay-import-btn"
            onClick={() => onImport(format, rawText, profileSlug || undefined)}
          >
            Validate & Load Replay
          </button>
          {importError && (
            <p className="callout callout-error" data-testid="replay-import-error">
              {importError}
            </p>
          )}
        </div>
      </section>

      {activeReplay && curStep && (
        <section className="card" data-testid="replay-controls-card">
          <div className="card-header">
            <h3>
              Replay: {activeReplay.record.record_id} ({activeReplay.record.profile_slug})
            </h3>
            <span className="mono-chip">
              Ply {replayPly} / {activeReplay.steps.length - 1}
            </span>
          </div>
          <p className="mono-small" data-testid="replay-root-zobrist">
            Root Zobrist: {activeReplay.root_zobrist_hex}
          </p>
          <p className="mono-small">Step Zobrist: {curStep.zobrist_hex}</p>
          <p className="muted">
            {curStep.label} | {curStep.phase_label}
          </p>
          <div className="opening-actions">
            <button type="button" className="btn btn-ghost btn-sm" onClick={() => onStepChange(0)}>
              |&lt; Start
            </button>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              disabled={replayPly === 0}
              onClick={() => onStepChange(Math.max(0, replayPly - 1))}
            >
              &lt; Prev
            </button>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              disabled={replayPly >= activeReplay.steps.length - 1}
              onClick={() => onStepChange(Math.min(activeReplay.steps.length - 1, replayPly + 1))}
            >
              Next &gt;
            </button>
            <button
              type="button"
              className="btn btn-ghost btn-sm"
              onClick={() => onStepChange(activeReplay.steps.length - 1)}
            >
              End &gt;|
            </button>
          </div>
        </section>
      )}
    </div>
  );
};
