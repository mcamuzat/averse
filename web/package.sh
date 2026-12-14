#!/bin/sh
# Rassemble la version web construite (web/build.sh) dans target/itch/, avec
# seulement ce que le navigateur charge, et en fait target/averse-web.zip :
# le fichier à déposer sur itch.io (type HTML, joué dans le navigateur).
set -e
cd "$(dirname "$0")/.."
out=target/itch
rm -rf "$out" target/averse-web.zip
mkdir -p "$out/pkg"
cp web/index.html web/synth.js "$out/"
cp web/pkg/averse.js web/pkg/averse_bg.wasm web/pkg/synth.wasm "$out/pkg/"
(cd "$out" && zip -qr ../averse-web.zip .)
ls -lh target/averse-web.zip
