import React, { useMemo, useState } from 'react';
import type { OpeningAtlasEntry } from '../types/api';

interface OpeningAtlasPanelProps {
  entries: OpeningAtlasEntry[];
  onLoadEntry: (entry: OpeningAtlasEntry) => void;
}

export const OpeningAtlasPanel: React.FC<OpeningAtlasPanelProps> = ({
  entries,
  onLoadEntry,
}) => {
  const [protoFilter, setProtoFilter] = useState<'all' | 'swap2' | 'soosyrv8' | 'free'>('all');

  const filtered = useMemo(() => {
    if (protoFilter === 'all') return entries;
    return entries.filter((e) => e.protocol === protoFilter);
  }, [entries, protoFilter]);

  return (
    <section className="card" data-testid="opening-atlas-panel">
      <div className="card-header">
        <h3>Opening Theory Atlas ({filtered.length} Archetypes)</h3>
        <div className="tab-pills">
          {(['all', 'soosyrv8', 'swap2', 'free'] as const).map((p) => (
            <button
              key={p}
              type="button"
              className={`pill-btn ${protoFilter === p ? 'active' : ''}`}
              onClick={() => setProtoFilter(p)}
            >
              {p.toUpperCase()}
            </button>
          ))}
        </div>
      </div>
      <div className="puzzle-list">
        {filtered.map((entry) => (
          <button
            key={entry.atlas_id}
            type="button"
            className="puzzle-item"
            onClick={() => onLoadEntry(entry)}
          >
            <div className="puzzle-top">
              <strong>{entry.title}</strong>
              <span className="mono-chip">Sharpness {entry.sharp_tactical_index}/10</span>
            </div>
            <p className="muted">{entry.historical_context}</p>
            <p className="mono-small">{entry.key_swap_principle}</p>
          </button>
        ))}
      </div>
    </section>
  );
};
