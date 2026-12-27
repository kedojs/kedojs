#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/.." && pwd)"
cd "$repo_root"

required_files=(
    "scripts/performance.sh"
    "scripts/bench.sh"
    "scripts/http_load.py"
    "scripts/profile.sh"
    "scripts/perf_env.sh"
    "tests/performance/startup.js"
    "tests/performance/eval.js"
    "tests/performance/callback.js"
    "tests/performance/fetch-local.js"
    "tests/performance/http-server.js"
    "tests/performance/console.js"
    "tests/performance/filesystem.js"
    "tests/performance/headers.js"
    "tests/performance/filesystem/read-file-kedo.js"
    "tests/performance/filesystem/read-file-kedo-async.js"
    "tests/streams/readable.js"
    "tests/module/index.js"
)

missing=()
for path in "${required_files[@]}"; do
    if [[ ! -f "$path" ]]; then
        missing+=("$path")
    fi
done

if (( ${#missing[@]} > 0 )); then
    printf 'Performance workload preflight failed. Missing file(s):\n' >&2
    printf '  %s\n' "${missing[@]}" >&2
    exit 1
fi

syntax_scripts=(
    "scripts/performance.sh"
    "scripts/bench.sh"
    "scripts/profile.sh"
    "scripts/perf_env.sh"
)

for script in "${syntax_scripts[@]}"; do
    bash -n "$script"
done

python3 -c 'from pathlib import Path; compile(Path("scripts/http_load.py").read_text(encoding="utf-8"), "scripts/http_load.py", "exec")'

bash scripts/bench.sh --help >/dev/null
bash scripts/performance.sh --help >/dev/null
bash scripts/profile.sh --help >/dev/null

categories=(
    all
    startup
    eval
    callback
    fetch
    http-server
    console
    filesystem
    headers
    streams
    module
)

for category in "${categories[@]}"; do
    pattern="${category})"
    if [[ "$category" == "fetch" ]]; then
        pattern="fetch | fetch-local)"
    elif [[ "$category" == "http-server" ]]; then
        pattern="http-server | server)"
    fi

    if ! grep -F "$pattern" scripts/bench.sh >/dev/null; then
        printf 'Performance workload preflight failed. Missing bench category: %s\n' \
            "$category" >&2
        exit 1
    fi
done

profile_tools=(
    samply
    flamegraph
    instruments
    allocations
    counters
    cpu
    dhat
)

for tool in "${profile_tools[@]}"; do
    if ! grep -F "${tool})" scripts/profile.sh >/dev/null; then
        printf 'Performance workload preflight failed. Missing profile tool: %s\n' \
            "$tool" >&2
        exit 1
    fi
done

make_targets=(
    bench
    bench-pkg
    bench-save
    bench-compare
    bench-e2e
    bench-e2e-fetch
    bench-e2e-server
    bench-e2e-streams
    dhat
    flamegraph
    profile-samply
    profile-instruments
    profile-allocations
    profile-counters
    profile-cpu
    perf-stat
    perf-branch
    perf-cache
)

for target in "${make_targets[@]}"; do
    if ! grep -Eq "^${target}:" Makefile; then
        printf 'Performance workload preflight failed. Missing Makefile target: %s\n' \
            "$target" >&2
        exit 1
    fi
done

printf 'Performance workload preflight passed.\n'
