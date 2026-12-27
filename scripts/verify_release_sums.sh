#!/usr/bin/env bash
set -euo pipefail

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  echo "Usage: verify_release_sums.sh [DIST_DIR]"
  exit 0
fi
if [[ "${1:-}" == -* ]]; then
  echo "Usage: verify_release_sums.sh [DIST_DIR]" >&2
  exit 1
fi

DIST_DIR="${1:-dist}"
if [[ ! -d "$DIST_DIR" ]]; then
  echo "ERROR: directory '$DIST_DIR' not found" >&2
  exit 1
fi

SHA_CMD="sha256sum"
if ! command -v sha256sum >/dev/null 2>&1; then
  SHA_CMD="shasum -a 256"
fi

manifest_list="$(mktemp "${TMPDIR:-/tmp}/fivefold-manifests.XXXXXX")"
trap 'rm -f "$manifest_list"' EXIT
if ! find "$DIST_DIR" -maxdepth 2 -name '*SHA256SUMS.txt' -print0 > "$manifest_list"; then
  echo "ERROR: unable to enumerate checksum manifests in '$DIST_DIR'" >&2
  exit 1
fi

verified=0
while IFS= read -r -d '' sum_file; do
  dir="$(dirname "$sum_file")"
  base="$(basename "$sum_file")"
  echo "Verifying $sum_file..."
  (cd "$dir" && $SHA_CMD -c "$base")
  verified=$((verified + 1))
done < "$manifest_list"

if [[ "$verified" -eq 0 ]]; then
  echo "ERROR: no SHA256SUMS.txt manifests found in '$DIST_DIR'" >&2
  exit 1
fi

echo "Verified $verified checksum manifest(s) cleanly."
