# Walkthrough 03: Acceptance Verification and Negative-Control Failure Recovery

This walkthrough demonstrates the independent proof/bundle verification pipeline and walks through diagnosing and recovering from a rejected acceptance bundle.

## 1. Independent Verification Pipeline

The verifier (`crates/fivefold-verify/`) has no dependency on `fivefold-search` or `fivefold-eval`. Running `make acceptance && make verify`:
1. Generates scenarios and frozen states (`audit_summary.json`), 3-seed ML training & holdout metrics (`training_report.json`), 120+ proof certificates (`proof_summary.json`), and 2,000 side/role-swapped arena games (`arena_summary.json`).
2. Writes `manifest.json` containing SHA-256 digests and sizes for every artifact.
3. Invokes `verify_bundle_directory` ([bundle_verifier.rs](../../crates/fivefold-verify/src/bundle_verifier.rs)) and `run_semantic_negative_controls` ([negative_controls.rs](../../crates/fivefold-verify/src/negative_controls.rs)).

![Semantic Negative Controls](../diagrams/rendered/09-semantic-negative-controls.svg)

## 2. Worked Failure and Recovery Path

Consider a regression where an AND-node defense reply is accidentally omitted during VCF/df-pn pruning (corresponding to Negative Control 1, `altered_defense_set`, or Negative Control 3, `wrong_profile_mismatch`):

### Step A: Failure Detection
Running `./target/release/fivefold-cli verify --bundle artifacts/acceptance --negative-controls` exits non-zero and records structured error codes in `verification_report.json`:
- Example code: `MISSING_DEFENSE_BRANCH` or `PROFILE_LEGALITY_VIOLATION` with the exact `certificate_id`, `node_id`, and missing legal coordinate.
- Crucially, re-computing `manifest.json` SHA-256 digests (`recompute_manifest_hashes` in `negative_controls.rs`) does **not** silence the failure, because the verifier replays every move and defense set directly against `fivefold-core` (`SlowBoardOracle` + `Board`).

### Step B: Diagnosis
1. Inspect the failing `ProofCertificate` JSON under `artifacts/acceptance/proofs/<certificate_id>.json`.
2. Compare the recorded defender edges at the failing `AndNode` against `fivefold-core` legal moves and `fivefold-threat/src/vcf_defense_proof.rs` counter-five / blocking filters.
3. Run `fivefold-cli proof-audit` (`pattern_proofs.rs`, `proof_audit_log.rs`) and `cargo test -p fivefold-verify` to isolate the failing branch rule.

### Step C: Fix and Re-Verify
1. Patch the defense generator or Renju legality filter cleanly so every winning threat response required by `fivefold-core` is included as an explicit child edge of the `AndNode` (or marks the node `Unresolved` if budget expires).
2. Rebuild and run targeted tests:
   ```bash
   cargo test -p fivefold-threat -p fivefold-verify
   ```
3. Re-run acceptance and verification end to end:
   ```bash
   make acceptance
   make verify
   ```
4. Confirm `verification_report.json` passes clean and `negative_controls_report.json` reports `passed_controls == 6` (`all_passed == true`).
