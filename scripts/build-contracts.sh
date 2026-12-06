#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

if ! command -v stellar >/dev/null 2>&1; then
  echo "error: stellar-cli is required (30.0.1 or newer)." >&2
  echo "       https://developers.stellar.org/docs/tools/cli/install-cli" >&2
  exit 1
fi

echo "Building Soroban contracts with stellar contract build..."
stellar contract build

echo
echo "Built artifacts:"
ls -1 target/wasm32v1-none/release/*.wasm
