# Fivefold Build Status

- **Repository**: `Aneesh495/fivefold`
- **Status**: All Verification & Acceptance Gates Passed

| Gate | Description | Status | Observed Evidence |
| --- | --- | --- | --- |
| Core Legality & Opening Oracle | RIF Gomoku, Swap2, Soosyrv-8, RIF Renju rules, slow oracle, small-board oracle | Passed | `16/16` RIF edge cases, `1,983` differential states (`0` mismatches) |
| Scenario & Frozen State Audit | >= 500 scenario fixtures and >= 5,000 frozen states | Passed | `520 / 520` scenarios, `5,200 / 5,200` frozen states (`audit_summary.json`) |
| Tactical Proof & Independent Verifier | >= 100 nontrivial proofs + >= 4 semantic negative controls | Passed | `120 / 120` proofs verified, `7 / 7` negative controls rejected cleanly |
| Arena & 3-Seed ML Evaluation | >= 2,000 side-swapped games across core profiles + holdout split | Passed | `2,000 / 2,000` paired games (`0` illegal), 3-seed ML leakage check passed |
| Frontend E2E, Docs & Release | Playable UI, Playwright E2E, 12 ADRs, 12 SVG diagrams, walkthroughs, Release | Passed | `11/11` Playwright E2E checks, 12 ADRs, 12 SVGs, 4 walkthroughs |
