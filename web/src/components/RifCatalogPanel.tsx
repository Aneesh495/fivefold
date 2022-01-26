import React, { useMemo, useState } from 'react';
import type { RifOpeningEntry } from '../types/api';

interface RifCatalogPanelProps {
  openings: RifOpeningEntry[];
  onLoadOpening: (opening: RifOpeningEntry) => void;
}

export const RifCatalogPanel: React.FC<RifCatalogPanelProps> = ({ openings, onLoadOpening }) => {
  const [filter, setFilter] = useState<'all' | 'direct' | 'indirect'>('all');

  const visible = useMemo(() => {
    if (filter === 'all') return openings;
    return openings.filter((o) => o.family === filter);
  }, [openings, filter]);

  return (
    <section className="card" data-testid="rif-catalog-panel">
      <div className="card-header">
        <h3>Official 26 RIF Renju Openings (D4-Canonical)</h3>
        <div className="tab-pills">
          {(['all', 'direct', 'indirect'] as const).map((f) => (
            <button
              key={f}
              type="button"
              className={`pill-btn ${filter === f ? 'active' : ''}`}
              onClick={() => setFilter(f)}
            >
              {f.toUpperCase()}
            </button>
          ))}
        </div>
      </div>

      <div className="puzzle-list">
        {visible.map((o) => (
          <button
            key={o.code}
            type="button"
            className="puzzle-item"
            onClick={() => onLoadOpening(o)}
          >
            <div className="puzzle-top">
              <strong>
                {o.code}: {o.name} ({o.japanese_name})
              </strong>
              <span className="mono-chip">{o.family}</span>
            </div>
            <p className="muted">{o.balance_note}</p>
          </button>
        ))}
      </div>
    </section>
  );
};
