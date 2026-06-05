#!/usr/bin/env bash
# =============================================================================
# bench.sh — End-to-end benchmarks comparing kedo vs other runtimes
# Usage: bash scripts/bench.sh [category]
# Categories: all, console, filesystem, headers, streams, module
# =============================================================================
set -euo pipefail

KEDO="./target/release/kedo"
WARMUP=10

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
BLUE='\033[0;34m'
NC='\033[0m' # No Color

info() { echo -e "${BLUE}[bench]${NC} $*"; }
ok()   { echo -e "${GREEN}[bench]${NC} $*"; }
err()  { echo -e "${RED}[bench]${NC} $*"; }

# Ensure release build exists
if [[ ! -f "$KEDO" ]]; then
    info "Building release binary..."
    make release
fi

# Check for hyperfine
if ! command -v hyperfine &>/dev/null; then
    err "hyperfine not found. Install: brew install hyperfine"
    exit 1
fi

CATEGORY="${1:-all}"

bench_console() {
    info "=== Console Performance ==="
    hyperfine \
        "deno run ./tests/performance/console.js" \
        "bun ./tests/performance/console.js" \
        "node ./tests/performance/console.js" \
        "$KEDO run ./tests/performance/console.js" \
        --warmup=$WARMUP --export-markdown results/console.md 2>/dev/null || true
}

bench_filesystem() {
    info "=== Filesystem Performance ==="
    hyperfine \
        "deno run ./tests/performance/filesystem.js" \
        "bun ./tests/performance/filesystem.js" \
        "node ./tests/performance/filesystem.js" \
        "$KEDO run ./tests/performance/filesystem.js" \
        --warmup=$WARMUP --export-markdown results/filesystem.md 2>/dev/null || true

    info "=== Filesystem Read (sync) ==="
    hyperfine \
        "deno run --allow-read --allow-write ./tests/performance/filesystem/read-file-deno.js" \
        "bun ./tests/performance/filesystem/read-file-node.js" \
        "node ./tests/performance/filesystem/read-file-node.js" \
        "$KEDO run ./tests/performance/filesystem/read-file-kedo.js" \
        --warmup=$WARMUP --export-markdown results/filesystem-read.md 2>/dev/null || true

    info "=== Filesystem Read (async) ==="
    hyperfine \
        "deno run --allow-read --allow-write ./tests/performance/filesystem/read-file-deno-async.js" \
        "bun ./tests/performance/filesystem/read-file-node-async.mjs" \
        "node ./tests/performance/filesystem/read-file-node-async.mjs" \
        "$KEDO run ./tests/performance/filesystem/read-file-kedo-async.js" \
        --warmup=$WARMUP --export-markdown results/filesystem-read-async.md 2>/dev/null || true
}

bench_headers() {
    info "=== Headers Performance ==="
    hyperfine \
        "deno run ./tests/performance/headers.js" \
        "bun ./tests/performance/headers.js" \
        "node ./tests/performance/headers.js" \
        "$KEDO run ./tests/performance/headers.js" \
        --warmup=$WARMUP --export-markdown results/headers.md 2>/dev/null || true
}

bench_streams() {
    info "=== Streams Performance ==="
    hyperfine \
        "$KEDO run ./tests/streams/readable.js" \
        --warmup=$WARMUP --export-markdown results/streams.md 2>/dev/null || true
}

bench_module() {
    info "=== Module Loading Performance ==="
    hyperfine \
        "deno run ./tests/module/index.js" \
        "bun ./tests/module/index.mjs" \
        "node ./tests/module/index.mjs" \
        "$KEDO run ./tests/module/index.js" \
        --warmup=$WARMUP --export-markdown results/module.md 2>/dev/null || true
}

# Create results directory
mkdir -p results

case "$CATEGORY" in
    console)    bench_console ;;
    filesystem) bench_filesystem ;;
    headers)    bench_headers ;;
    streams)    bench_streams ;;
    module)     bench_module ;;
    all)
        bench_console
        bench_filesystem
        bench_headers
        bench_streams
        bench_module
        ok "All benchmarks complete. Results in results/"
        ;;
    *)
        err "Unknown category: $CATEGORY"
        echo "Usage: $0 [all|console|filesystem|headers|streams|module]"
        exit 1
        ;;
esac
