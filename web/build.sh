#!/bin/sh
# Construit la version web (muette) dans web/pkg, puis : 
#   python3 -m http.server -d web 8080   et ouvrir http://localhost:8080
set -e
cd "$(dirname "$0")/.."
cargo build --profile web --target wasm32-unknown-unknown --bin averse
wasm-bindgen --target web --no-typescript --out-dir web/pkg \
    target/wasm32-unknown-unknown/web/averse.wasm
if command -v wasm-opt >/dev/null; then
    wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int \
        web/pkg/averse_bg.wasm -o web/pkg/averse_bg.wasm
fi
ls -lh web/pkg/averse_bg.wasm
