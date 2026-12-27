#!/usr/bin/env bash
# Print benchmark environment metadata as Markdown.
set -euo pipefail

if [[ -d "${HOME}/.cargo/bin" ]]; then
    PATH="${HOME}/.cargo/bin:${PATH}"
fi

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/.." && pwd)"

section() {
    printf "\n## %s\n\n" "$1"
}

kv() {
    printf -- "- %s: %s\n" "$1" "${2:-unknown}"
}

command_or_unknown() {
    if command -v "$1" >/dev/null 2>&1; then
        "$@" 2>/dev/null || printf "unknown\n"
    else
        printf "unavailable\n"
    fi
}

printf "# KedoJS Performance Environment\n"

section "Run"
kv "captured_at_utc" "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
kv "repo" "${repo_root}"
kv "git_commit" "$(git -C "${repo_root}" rev-parse HEAD 2>/dev/null || printf "unknown")"
if git -C "${repo_root}" diff --quiet --ignore-submodules -- 2>/dev/null; then
    kv "dirty_worktree" "no"
else
    kv "dirty_worktree" "yes"
fi

section "Build"
kv "rustc" "$(rustc -V 2>/dev/null || printf "unknown")"
kv "cargo" "$(cargo -V 2>/dev/null || printf "unknown")"
kv "target" "$(rustc -Vv 2>/dev/null | awk -F': ' '/host/ { print $2; exit }' || printf "unknown")"
kv "RUSTFLAGS" "${RUSTFLAGS:-}"
kv "RUST_JSC_BUILD_MODE" "${RUST_JSC_BUILD_MODE:-}"
kv "RUST_JSC_LIB_DIR" "${RUST_JSC_LIB_DIR:-}"
kv "RUST_JSC_ARCHIVE" "${RUST_JSC_ARCHIVE:-}"

section "Host"
kv "uname" "$(uname -a 2>/dev/null || printf "unknown")"
if command -v lscpu >/dev/null 2>&1; then
    printf '```text\n'
    lscpu | sed -n '1,28p'
    printf '```\n'
elif command -v sysctl >/dev/null 2>&1; then
    kv "cpu_brand" "$(sysctl -n machdep.cpu.brand_string 2>/dev/null || printf "unknown")"
    kv "logical_cpus" "$(sysctl -n hw.logicalcpu 2>/dev/null || printf "unknown")"
    kv "physical_cpus" "$(sysctl -n hw.physicalcpu 2>/dev/null || printf "unknown")"
    kv "memory_bytes" "$(sysctl -n hw.memsize 2>/dev/null || printf "unknown")"
else
    printf "CPU metadata unavailable.\n"
fi

section "Tools"
kv "hyperfine" "$(command_or_unknown hyperfine --version | head -1)"
kv "samply" "$(command_or_unknown samply --version | head -1)"
kv "cargo-flamegraph" "$(command_or_unknown cargo-flamegraph --version | head -1)"
kv "perf" "$(command_or_unknown perf --version | head -1)"

section "Notes"
printf -- "- CPU governor / power mode:\n"
printf -- "- Thermal throttling:\n"
printf -- "- Container or VM:\n"
printf -- "- Background load:\n"
printf -- "- Filesystem/cache state:\n"
printf -- "- Network topology:\n"
