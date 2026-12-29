#!/bin/sh
set -eu
cd "$(dirname "$0")"
test -f Cargo.lock
cargo build --locked --release --target wasm32-unknown-unknown
rm -rf dist
mkdir -p dist/pkg
cp index.html lab.css lab.js worker.js dist/
wasm-bindgen --target web --out-dir dist/pkg target/wasm32-unknown-unknown/release/fivefold_browser.wasm
touch dist/.nojekyll
