#!/usr/bin/env bash
# =============================================================================
# profile.sh — Profiling helper for kedo runtime (macOS)
# Usage: bash scripts/profile.sh <tool> <script>
#
# Tools:
#   samply         — Record with samply (Firefox Profiler UI)
#   flamegraph     — Generate flamegraph SVG
#   instruments    — macOS Instruments Time Profiler
#   allocations    — macOS Instruments Allocations
#   counters       — macOS Instruments CPU Counters (cycles, cache, branch)
#   cpu            — macOS Instruments CPU Profiler (lightweight sampling)
#   dhat           — dhat heap allocation profiling
#
# Examples:
#   bash scripts/profile.sh samply ./tests/web/fetch.js
#   bash scripts/profile.sh dhat ./tests/performance/console.js
#   bash scripts/profile.sh counters ./tests/web/fetch.js
# =============================================================================
set -euo pipefail

KEDO="./target/release/kedo"
KEDO_DEBUG="./target/debug/kedo"

RED='\033[0;31m'
GREEN='\033[0;32m'
BLUE='\033[0;34m'
YELLOW='\033[0;33m'
NC='\033[0m'

info() { echo -e "${BLUE}[profile]${NC} $*"; }
ok()   { echo -e "${GREEN}[profile]${NC} $*"; }
warn() { echo -e "${YELLOW}[profile]${NC} $*"; }
err()  { echo -e "${RED}[profile]${NC} $*" >&2; }

usage() {
    local exit_code="${1:-1}"
    echo "Usage: $0 <tool> <script>"
    echo ""
    echo "Tools:"
    echo "  samply         Firefox Profiler UI recording"
    echo "  flamegraph     Generate flamegraph SVG"
    echo "  instruments    macOS Instruments Time Profiler"
    echo "  allocations    macOS Instruments Allocations"
    echo "  counters       macOS Instruments CPU Counters"
    echo "  cpu            macOS Instruments CPU Profiler"
    echo "  dhat           dhat heap allocation profiling"
    echo ""
    echo "Examples:"
    echo "  $0 samply ./tests/web/fetch.js"
    echo "  $0 dhat ./tests/performance/console.js"
    echo "  $0 counters ./tests/web/fetch.js"
    exit "$exit_code"
}

ensure_release() {
    if [[ ! -f "$KEDO" ]]; then
        info "Building release binary (with frame pointers)..."
        RUSTFLAGS='-Cforce-frame-pointers=yes' cargo build --release --manifest-path ./cli/Cargo.toml
    fi
}

TOOL="${1:-}"
SCRIPT="${2:-}"

case "$TOOL" in
    -h | --help | help)
        usage 0
        ;;
esac

if [[ -z "$TOOL" || -z "$SCRIPT" ]]; then
    usage
fi

if [[ ! -f "$SCRIPT" ]]; then
    err "Script not found: $SCRIPT"
    exit 1
fi

case "$TOOL" in
    samply)
        if ! command -v samply &>/dev/null; then
            err "samply not found. Install: cargo install samply"
            exit 1
        fi
        ensure_release
        info "Recording with samply..."
        samply record "$KEDO" run "$SCRIPT"
        ;;

    flamegraph)
        if ! command -v cargo-flamegraph &>/dev/null; then
            err "cargo-flamegraph not found. Install: cargo install flamegraph"
            exit 1
        fi
        info "Generating flamegraph..."
        RUSTFLAGS='-Cforce-frame-pointers=yes' cargo flamegraph --root --bin kedo -- run "$SCRIPT"
        ok "Flamegraph saved to flamegraph.svg"
        ;;

    instruments)
        ensure_release
        info "Recording with Instruments (Time Profiler)..."
        xcrun xctrace record --template "Time Profiler" --launch -- "$KEDO" run "$SCRIPT"
        ok "Trace saved. Open with: open *.trace"
        ;;

    allocations)
        ensure_release
        info "Recording with Instruments (Allocations)..."
        xcrun xctrace record --template "Allocations" --launch -- "$KEDO" run "$SCRIPT"
        ok "Trace saved. Open with: open *.trace"
        ;;

    counters)
        ensure_release
        info "Recording with Instruments (CPU Counters)..."
        xcrun xctrace record --template "CPU Counters" --launch -- "$KEDO" run "$SCRIPT"
        ok "Trace saved. Open with: open *.trace"
        ;;

    cpu)
        ensure_release
        info "Recording with Instruments (CPU Profiler)..."
        xcrun xctrace record --template "CPU Profiler" --launch -- "$KEDO" run "$SCRIPT"
        ok "Trace saved. Open with: open *.trace"
        ;;

    dhat)
        info "Building with dhat-heap feature..."
        cargo build --manifest-path ./cli/Cargo.toml --features dhat-heap
        info "Running dhat heap profiling on: $SCRIPT"
        "$KEDO_DEBUG" run "$SCRIPT"
        ok "Output: dhat-heap.json"
        ok "View at: https://nnethercote.github.io/dh_view/dh_view.html"
        ;;

    *)
        err "Unknown tool: $TOOL"
        usage
        ;;
esac
