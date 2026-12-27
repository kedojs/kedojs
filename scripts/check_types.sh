#!/usr/bin/env bash
set -euo pipefail

if ! command -v tsc >/dev/null 2>&1; then
    echo "TypeScript compiler not found. Install TypeScript and rerun: tsc -p tests/types/tsconfig.json --noEmit" >&2
    exit 127
fi

tsc -p tests/types/tsconfig.json --noEmit
