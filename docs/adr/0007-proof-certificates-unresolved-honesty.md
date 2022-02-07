# ADR-0007: Hash-Addressed ProofCertificates and Honest Resource Unresolved States

## Status
Accepted

## Context
Engines often confuse heuristic high-score cutoffs (`score >= 10_000`) with genuine forced-win proofs, or emit raw proof paths without checking all defensive counter-threats.

## Decision
Represent all tactical and small-board exact outcomes with `ProofCertificate` (`crates/fivefold-threat/src/certificate.rs`), explicitly separating `ProofStatus::ProvedWin`, `ProofStatus::ProvedLoss`, and `ProofStatus::ProvedDraw` from `ProofStatus::Unresolved { reason, nodes_explored, best_heuristic_move }`. Hash every certificate body (excluding the digest field) with SHA-256 via `finalize_hash()`. When node, time, or depth bounds expire, return `Unresolved` with the exact termination reason instead of guessing an outcome.

## Consequences
- Acceptance bundles and negative-control harnesses can detect any bit-flip in DAG structure, lemma classification, root position, or rule profile.
- Timeout / node exhaustion paths remain transparent to UI and CLI consumers.
