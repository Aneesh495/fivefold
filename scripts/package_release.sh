#!/usr/bin/env bash
set -euo pipefail

TAG="${1:-v0.1.0}"
OS_LABEL="${2:-$(uname -s | tr '[:upper:]' '[:lower:]')-$(uname -m)}"
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIST_DIR="$ROOT_DIR/dist"
STAGE_DIR="$DIST_DIR/fivefold-${TAG}-${OS_LABEL}"

rm -rf "$STAGE_DIR"
mkdir -p "$STAGE_DIR/web" "$STAGE_DIR/docs" "$DIST_DIR"

if [[ ! -x "$ROOT_DIR/target/release/fivefold-cli" ]]; then
  echo "Building release binary..."
  (cd "$ROOT_DIR" && cargo build --locked --release --bin fivefold-cli)
fi

if [[ ! -f "$ROOT_DIR/web/dist/index.html" ]]; then
  echo "Building frontend distribution..."
  (cd "$ROOT_DIR/web" && npm run build)
fi

cp "$ROOT_DIR/target/release/fivefold-cli" "$STAGE_DIR/fivefold-cli"
cp -R "$ROOT_DIR/web/dist" "$STAGE_DIR/web/dist"
cp "$ROOT_DIR/README.md" "$STAGE_DIR/README.md"
cp "$ROOT_DIR/Makefile" "$STAGE_DIR/Makefile"

# Copy redistributable acceptance evidence if present.
if [[ -d "$ROOT_DIR/artifacts/acceptance" ]]; then
  mkdir -p "$STAGE_DIR/evidence"
  for f in \
    audit_summary.json \
    proof_summary.json \
    arena_summary.json \
    training_report.json \
    verification_report.json \
    negative_controls_report.json \
    evidence_index.json \
    manifest.json
  do
    if [[ -f "$ROOT_DIR/artifacts/acceptance/$f" ]]; then
      cp "$ROOT_DIR/artifacts/acceptance/$f" "$STAGE_DIR/evidence/$f"
    fi
  done
fi

ARCHIVE_NAME="fivefold-${TAG}-${OS_LABEL}.tar.gz"
tar -C "$DIST_DIR" -czf "$DIST_DIR/$ARCHIVE_NAME" "fivefold-${TAG}-${OS_LABEL}"
rm -rf "$STAGE_DIR"

SHA_CMD="sha256sum"
if ! command -v sha256sum >/dev/null 2>&1; then
  SHA_CMD="shasum -a 256"
fi

(
  cd "$DIST_DIR"
  $SHA_CMD "$ARCHIVE_NAME" > "${ARCHIVE_NAME}.SHA256SUMS.txt"
)

cat > "$DIST_DIR/RELEASE_NOTES.md" <<EOF
# Fivefold ${TAG}

Gomoku and RIF Renju game engine, proof generator/verifier, self-play evaluation toolkit, and web workbench.

## Included Assets
- \`${ARCHIVE_NAME}\`: Compiled \`fivefold-cli\` binary, prebuilt \`web/dist\` single-page interface, and acceptance evidence JSONs (when built locally from an accepted tree).
- \`${ARCHIVE_NAME}.SHA256SUMS.txt\`: SHA-256 verification digest.

## Verification
Run the following after extracting:
\`\`\`bash
shasum -a 256 -c ${ARCHIVE_NAME}.SHA256SUMS.txt
tar -xzf ${ARCHIVE_NAME}
cd fivefold-${TAG}-${OS_LABEL}
./fivefold-cli doctor
./fivefold-cli serve --addr 127.0.0.1:8787 --web-dist ./web/dist
\`\`\`
EOF

echo "Packaged: $DIST_DIR/$ARCHIVE_NAME"
