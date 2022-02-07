# Fivefold Failure Runbook

Operational diagnostics and recovery procedures for build, verification, search, browser, and release issues.

## 1. TLS / Registry Errors During `cargo build` or `cargo test`

- **Symptom**: Cargo fails fetching or checking crates due to custom proxy/CA environment settings.
- **Root Cause**: Missing CA bundle variable in subprocess environment.
- **Recovery**:
  ```bash
  export CARGO_HTTP_CAINFO="${SSL_CERT_FILE}"
  cargo build --release --workspace
  ```
  Or run `--offline` if `Cargo.lock` and local crate caches are warm.

## 2. Acceptance Gate or Timeout Runs Too Slowly in Debug Mode

- **Symptom**: `fivefold-cli acceptance` or `bench` spends minutes per suite when invoked with `cargo run`.
- **Root Cause**: Unoptimized debug binary slows bitmask tight loops and PVS search by an order of magnitude.
- **Recovery**: Always invoke `make acceptance`, `make bench`, and `make prove-threat`, which execute `cargo run --release --bin fivefold-cli`.

## 3. Verifier Rejects a Bundle (`verify_bundle_directory` Failure)

- **Symptom**: `make verify` exits non-zero reporting missing proof branches, hash mismatch, or rule profile mismatch.
- **Recovery Steps**:
  1. Inspect `artifacts/acceptance/verification_report.json` to locate the exact offending `certificate_id`, `control_id`, or `manifest` key.
  2. Do **not** manually patch `manifest.json` alone; semantic validation re-checks `RootHash`, legal move transitions, and complete `AND`-node defense coverage.
  3. Run `./target/release/fivefold-cli differential-check --sequences 50 --plies 40` to check for board/oracle divergence.
  4. Re-generate proofs and evidence (`make acceptance && make verify`) after fixing the underlying core or threat defect.
  See Walkthrough 03 ([03-acceptance-and-negative-control-recovery.md](walkthroughs/03-acceptance-and-negative-control-recovery.md)) for a full worked recovery example.

## 4. Browser UI Shows Out-of-Sync State or Stale `web/dist`

- **Symptom**: Frontend changes do not appear at `http://127.0.0.1:8787`, or API errors fail with 404.
- **Recovery**:
  1. Rebuild the SPA bundle cleanly: `cd web && npm run build`.
  2. Restart `fivefold-cli serve --addr 127.0.0.1:8787 --web-dist web/dist`.
  3. Confirm `/api/health` returns HTTP 200 before running browser tests.

## 5. Renju False Foul Dispute in User Play

- **Symptom**: User believes a move in `renju-rif-2023` or `renju-rif-soosyrv8` is a legal or illegal 3-3.
- **Diagnostic**:
  - Enable `Inspect Legality` in the board UI or query `POST /api/games/{id}/analyze`.
  - Check `crates/fivefold-core/src/renju_diagnostics.rs` and the 16 curated cases in `renju_curriculum.rs` (loadable live from the UI Renju Curriculum panel).
  - Verify whether exact-5 precedence overrides a concurrent foul or whether a candidate three's open-four extension is blocked recursively.

## 6. Release Checksum Verification Failure

- **Symptom**: `scripts/verify_release_sums.sh` fails after packaging.
- **Recovery**: Re-run `scripts/package_release.sh <TAG> <OS_LABEL>` cleanly after all acceptance JSONs and release binaries are built, ensuring `dist/` is clean of stale archives from earlier builds.
