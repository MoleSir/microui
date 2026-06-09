#!/usr/bin/env bash

set -e

EXAMPLE=canvas2d_demo
DIST_DIR=web-dist
PORT=8000

echo "==> Checking wasm target"

if ! rustup target list --installed | grep -q wasm32-unknown-unknown; then
    echo "Installing wasm32-unknown-unknown..."
    rustup target add wasm32-unknown-unknown
fi

echo "==> Checking wasm-bindgen"

if ! command -v wasm-bindgen >/dev/null 2>&1; then
    echo "Error: wasm-bindgen not found"
    echo
    echo "Install with:"
    echo "cargo install wasm-bindgen-cli"
    exit 1
fi

echo "==> Building example"

cargo build \
    --example ${EXAMPLE} \
    --target wasm32-unknown-unknown \
    --features canvas2d-backend

mkdir -p "${DIST_DIR}"

echo "==> Generating bindings"

wasm-bindgen \
    --target web \
    target/wasm32-unknown-unknown/debug/examples/${EXAMPLE}.wasm \
    --out-dir "${DIST_DIR}"

echo "==> Copying html"

cp examples/${EXAMPLE}.html "${DIST_DIR}/"

echo "==> Starting server"

echo
echo "Open:"
echo "http://localhost:${PORT}/${EXAMPLE}.html"
echo

python3 -m http.server "${PORT}" --directory "${DIST_DIR}"