#!/bin/sh
# Construit la version web (muette) dans web/pkg, puis :
#   python3 -m http.server -d web 8080   et ouvrir http://localhost:8080
set -e
cd "$(dirname "$0")/.."
cargo build --profile web --target wasm32-unknown-unknown -p averse --bin averse
cargo build --profile web --target wasm32-unknown-unknown -p averse-synth
wasm-bindgen --target web --no-typescript --out-dir web/pkg \
    target/wasm32-unknown-unknown/web/averse.wasm
# Le synthé du fil audio : un module brut, sans wasm-bindgen.
cp target/wasm32-unknown-unknown/web/averse_synth.wasm web/pkg/synth.wasm
# wasm-opt est facultatif : s'il manque ou ne lit pas ce wasm (version trop
# ancienne), on garde la sortie de wasm-bindgen telle quelle.
optimize() {
    if wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int \
        "$1" -o web/pkg/opt.wasm; then
        mv web/pkg/opt.wasm "$1"
    else
        rm -f web/pkg/opt.wasm
        echo "wasm-opt a échoué : $1 non optimisé" >&2
    fi
}
if command -v wasm-opt >/dev/null; then
    optimize web/pkg/averse_bg.wasm
    optimize web/pkg/synth.wasm
fi
ls -lh web/pkg/averse_bg.wasm web/pkg/synth.wasm
