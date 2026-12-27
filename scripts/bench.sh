#!/usr/bin/env bash
# End-to-end benchmark entry point for KedoJS.
#
# Usage: bash scripts/bench.sh [category]
# Categories: all, startup, eval, callback, fetch, http-server, console,
# filesystem, headers, streams, module
set -euo pipefail

if [[ -d "${HOME}/.cargo/bin" ]]; then
    PATH="${HOME}/.cargo/bin:${PATH}"
fi

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/.." && pwd)"
cd "$repo_root"

KEDO="${KEDO:-./target/release/kedo}"
WARMUP="${WARMUP:-10}"
RESULTS_DIR="${RESULTS_DIR:-results}"
REQUIRE_COMPARISON_TOOLS="${REQUIRE_COMPARISON_TOOLS:-0}"
HTTP_BENCH_REQUESTS="${HTTP_BENCH_REQUESTS:-1000}"
HTTP_BENCH_CONCURRENCY="${HTTP_BENCH_CONCURRENCY:-16}"
HTTP_BENCH_TIMEOUT="${HTTP_BENCH_TIMEOUT:-10}"
HTTP_BENCH_READY_TIMEOUT_MS="${HTTP_BENCH_READY_TIMEOUT_MS:-5000}"
default_jsc_lib_dir="$(cd "${repo_root}/.." && pwd)/rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib"
RUST_JSC_BUILD_MODE="${RUST_JSC_BUILD_MODE:-download}"
RUST_JSC_LIB_DIR="${RUST_JSC_LIB_DIR:-${default_jsc_lib_dir}}"
export RUST_JSC_BUILD_MODE RUST_JSC_LIB_DIR

RED='\033[0;31m'
GREEN='\033[0;32m'
BLUE='\033[0;34m'
NC='\033[0m'

info() { printf "%b[bench]%b %s\n" "$BLUE" "$NC" "$*"; }
ok() { printf "%b[bench]%b %s\n" "$GREEN" "$NC" "$*"; }
err() { printf "%b[bench]%b %s\n" "$RED" "$NC" "$*" >&2; }

usage() {
    cat <<'USAGE'
Usage: bash scripts/bench.sh [all|startup|eval|callback|fetch|http-server|console|filesystem|headers|streams|module]

Environment:
  RESULTS_DIR                 Output directory for hyperfine artifacts.
  WARMUP                      Hyperfine warmup count. Default: 10.
  KEDO                        Kedo executable path. Default: ./target/release/kedo.
  HTTP_BENCH_REQUESTS         Server benchmark request count. Default: 1000.
  HTTP_BENCH_CONCURRENCY      Server benchmark worker connections. Default: 16.
  HTTP_BENCH_TIMEOUT          Server benchmark socket timeout seconds. Default: 10.
  REQUIRE_COMPARISON_TOOLS=1  Fail if deno, bun, or node are unavailable.
  SKIP_JSC_PREFLIGHT=1        Skip JavaScriptCore link preflight.
USAGE
}

require_tool() {
    if ! command -v "$1" >/dev/null 2>&1; then
        err "$1 not found"
        return 1
    fi
}

preflight_jsc() {
    if [[ "${SKIP_JSC_PREFLIGHT:-0}" == "1" ]]; then
        return 0
    fi

    bash scripts/check_jsc_link.sh
}

ensure_release_binary() {
    preflight_jsc

    if [[ -x "$KEDO" ]]; then
        return 0
    fi

    info "Building release binary..."
    make release
}

add_optional_command() {
    local -n commands_ref="$1"
    local tool="$2"
    local command="$3"

    if command -v "$tool" >/dev/null 2>&1; then
        commands_ref+=("$command")
        return 0
    fi

    if [[ "$REQUIRE_COMPARISON_TOOLS" == "1" ]]; then
        err "Required comparison tool is unavailable: $tool"
        return 1
    fi

    info "Skipping unavailable comparison tool: $tool"
}

run_hyperfine() {
    local name="$1"
    shift
    local commands=("$@")

    if (( ${#commands[@]} == 0 )); then
        err "No commands configured for benchmark: $name"
        return 1
    fi

    mkdir -p "$RESULTS_DIR"
    info "=== ${name} ==="
    hyperfine \
        --warmup "$WARMUP" \
        --export-markdown "$RESULTS_DIR/${name}.md" \
        --export-json "$RESULTS_DIR/${name}.json" \
        "${commands[@]}"
}

bench_startup() {
    local commands=("$KEDO run ./tests/performance/startup.js")
    run_hyperfine "startup" "${commands[@]}"
}

bench_eval() {
    local commands=()
    add_optional_command commands deno "deno run ./tests/performance/eval.js"
    add_optional_command commands bun "bun ./tests/performance/eval.js"
    add_optional_command commands node "node ./tests/performance/eval.js"
    commands+=("$KEDO run ./tests/performance/eval.js")
    run_hyperfine "eval" "${commands[@]}"
}

bench_callback() {
    local commands=()
    add_optional_command commands deno "deno run ./tests/performance/callback.js"
    add_optional_command commands bun "bun ./tests/performance/callback.js"
    add_optional_command commands node "node ./tests/performance/callback.js"
    commands+=("$KEDO run ./tests/performance/callback.js")
    run_hyperfine "callback" "${commands[@]}"
}

bench_fetch() {
    local commands=("$KEDO run ./tests/performance/fetch-local.js")
    run_hyperfine "fetch-local" "${commands[@]}"
}

cleanup_server() {
    local pid="$1"

    if [[ -n "$pid" ]] && kill -0 "$pid" >/dev/null 2>&1; then
        kill "$pid" >/dev/null 2>&1 || true
        wait "$pid" >/dev/null 2>&1 || true
    fi
}

wait_for_http_server() {
    local log_file="$1"
    local pid="$2"
    local attempts=$(( (HTTP_BENCH_READY_TIMEOUT_MS + 99) / 100 ))
    local ready_line

    for _ in $(seq 1 "$attempts"); do
        ready_line="$(grep -m1 '^KEDO_HTTP_BENCH_READY ' "$log_file" || true)"
        if [[ -n "$ready_line" ]]; then
            printf '%s\n' "${ready_line#KEDO_HTTP_BENCH_READY }"
            return 0
        fi

        if ! kill -0 "$pid" >/dev/null 2>&1; then
            err "HTTP benchmark server exited before readiness"
            sed -n '1,120p' "$log_file" >&2 || true
            return 1
        fi

        sleep 0.1
    done

    err "Timed out waiting for HTTP benchmark server readiness"
    sed -n '1,120p' "$log_file" >&2 || true
    return 1
}

bench_http_server() {
    local server_pid=""
    local server_log="$RESULTS_DIR/http-server.log"
    local load_json="$RESULTS_DIR/http-server.json"
    local url
    local status

    mkdir -p "$RESULTS_DIR"
    "$KEDO" run ./tests/performance/http-server.js >"$server_log" 2>&1 &
    server_pid="$!"

    if ! url="$(wait_for_http_server "$server_log" "$server_pid")"; then
        cleanup_server "$server_pid"
        return 1
    fi

    info "=== http-server ==="
    info "Server ready at $url"

    set +e
    python3 scripts/http_load.py \
        --url "$url" \
        --requests "$HTTP_BENCH_REQUESTS" \
        --concurrency "$HTTP_BENCH_CONCURRENCY" \
        --timeout "$HTTP_BENCH_TIMEOUT" \
        --output "$load_json"
    status="$?"
    set -e

    cleanup_server "$server_pid"
    return "$status"
}

bench_console() {
    local commands=()
    add_optional_command commands deno "deno run ./tests/performance/console.js"
    add_optional_command commands bun "bun ./tests/performance/console.js"
    add_optional_command commands node "node ./tests/performance/console.js"
    commands+=("$KEDO run ./tests/performance/console.js")
    run_hyperfine "console" "${commands[@]}"
}

bench_filesystem() {
    local commands=()
    add_optional_command commands deno "deno run --allow-read --allow-write ./tests/performance/filesystem.js"
    add_optional_command commands bun "bun ./tests/performance/filesystem.js"
    add_optional_command commands node "node ./tests/performance/filesystem.js"
    commands+=("$KEDO run ./tests/performance/filesystem.js")
    run_hyperfine "filesystem" "${commands[@]}"

    commands=()
    add_optional_command commands deno "deno run --allow-read --allow-write ./tests/performance/filesystem/read-file-deno.js"
    add_optional_command commands bun "bun ./tests/performance/filesystem/read-file-node.js"
    add_optional_command commands node "node ./tests/performance/filesystem/read-file-node.js"
    commands+=("$KEDO run ./tests/performance/filesystem/read-file-kedo.js")
    run_hyperfine "filesystem-read" "${commands[@]}"

    commands=()
    add_optional_command commands deno "deno run --allow-read --allow-write ./tests/performance/filesystem/read-file-deno-async.js"
    add_optional_command commands bun "bun ./tests/performance/filesystem/read-file-node-async.mjs"
    add_optional_command commands node "node ./tests/performance/filesystem/read-file-node-async.mjs"
    commands+=("$KEDO run ./tests/performance/filesystem/read-file-kedo-async.js")
    run_hyperfine "filesystem-read-async" "${commands[@]}"
}

bench_headers() {
    local commands=()
    add_optional_command commands deno "deno run ./tests/performance/headers.js"
    add_optional_command commands bun "bun ./tests/performance/headers.js"
    add_optional_command commands node "node ./tests/performance/headers.js"
    commands+=("$KEDO run ./tests/performance/headers.js")
    run_hyperfine "headers" "${commands[@]}"
}

bench_streams() {
    local commands=("$KEDO run ./tests/streams/readable.js")
    run_hyperfine "streams" "${commands[@]}"
}

bench_module() {
    local commands=()
    add_optional_command commands deno "deno run ./tests/module/index.js"
    add_optional_command commands bun "bun ./tests/module/index.mjs"
    add_optional_command commands node "node ./tests/module/index.mjs"
    commands+=("$KEDO run ./tests/module/index.js")
    run_hyperfine "module-load" "${commands[@]}"
}

CATEGORY="${1:-all}"

case "$CATEGORY" in
    -h | --help | help)
        usage
        exit 0
        ;;
esac

require_tool python3
if [[ "$CATEGORY" != "http-server" && "$CATEGORY" != "server" ]]; then
    require_tool hyperfine
fi
ensure_release_binary

case "$CATEGORY" in
    startup) bench_startup ;;
    eval) bench_eval ;;
    callback) bench_callback ;;
    fetch | fetch-local) bench_fetch ;;
    http-server | server) bench_http_server ;;
    console) bench_console ;;
    filesystem) bench_filesystem ;;
    headers) bench_headers ;;
    streams) bench_streams ;;
    module) bench_module ;;
    all)
        bench_startup
        bench_eval
        bench_callback
        bench_fetch
        bench_http_server
        bench_console
        bench_filesystem
        bench_headers
        bench_streams
        bench_module
        ok "All benchmarks complete. Results in $RESULTS_DIR/"
        ;;
    *)
        err "Unknown category: $CATEGORY"
        usage
        exit 1
        ;;
esac
