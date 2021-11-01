import React from 'react';
import type { ProofCertificate, ProofDagNode } from '../types/api';

interface ProofGraphSvgProps {
  certificate: ProofCertificate;
}

export const ProofGraphSvg: React.FC<ProofGraphSvgProps> = ({ certificate }) => {
  const nodes = certificate.dag.nodes.slice(0, 14);
  if (nodes.length === 0) return null;

  // Build simple BFS depth levels from root_id for clean top-down SVG layout.
  const depthMap = new Map<number, number>();
  const queue: number[] = [certificate.dag.root_id];
  depthMap.set(certificate.dag.root_id, 0);
  while (queue.length > 0) {
    const id = queue.shift()!;
    const d = depthMap.get(id) ?? 0;
    const node = nodes.find((n) => n.id === id);
    if (!node) continue;
    for (const e of node.children) {
      if (!depthMap.has(e.child_id)) {
        depthMap.set(e.child_id, d + 1);
        queue.push(e.child_id);
      }
    }
  }

  const levels = new Map<number, ProofDagNode[]>();
  for (const n of nodes) {
    const lv = depthMap.get(n.id) ?? 0;
    const arr = levels.get(lv) ?? [];
    arr.push(n);
    levels.set(lv, arr);
  }

  const posMap = new Map<number, { x: number; y: number }>();
  const width = 480;
  for (const [lv, group] of levels.entries()) {
    const step = width / (group.length + 1);
    group.forEach((n, idx) => {
      posMap.set(n.id, { x: step * (idx + 1), y: 28 + lv * 58 });
    });
  }

  const maxLv = Math.max(...Array.from(levels.keys()), 0);
  const height = Math.max(90, (maxLv + 1) * 58 + 20);

  return (
    <svg viewBox={`0 0 ${width} ${height}`} className="proof-dag-svg" aria-label="Proof DAG diagram">
      <defs>
        <marker id="arrow" markerWidth="6" markerHeight="6" refX="5" refY="3" orient="auto">
          <path d="M0,0 L6,3 L0,6 Z" fill="#436683" />
        </marker>
      </defs>
      {nodes.map((n) => {
        const p1 = posMap.get(n.id);
        if (!p1) return null;
        return n.children.map((e, ei) => {
          const p2 = posMap.get(e.child_id);
          if (!p2) return null;
          return (
            <line
              key={`${n.id}-${e.child_id}-${ei}`}
              x1={p1.x}
              y1={p1.y + 14}
              x2={p2.x}
              y2={p2.y - 14}
              stroke="#436683"
              strokeWidth="1.5"
              markerEnd="url(#arrow)"
            />
          );
        });
      })}
      {nodes.map((n) => {
        const p = posMap.get(n.id);
        if (!p) return null;
        const fill =
          n.node_kind === 'terminal_win'
            ? '#daf2e3'
            : n.node_kind === 'and_node'
            ? '#fdebd3'
            : '#e6f2fa';
        return (
          <g key={n.id} transform={`translate(${p.x - 42}, ${p.y - 13})`}>
            <rect width="84" height="26" rx="6" fill={fill} stroke="#335574" strokeWidth="1.2" />
            <text x="42" y="17" textAnchor="middle" fontSize="9.5" fontFamily="monospace" fill="#1f2428">
              #{n.id} {n.node_kind.replace('_node', '')}
            </text>
          </g>
        );
      })}
    </svg>
  );
};
