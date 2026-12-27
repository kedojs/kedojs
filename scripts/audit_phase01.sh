#!/usr/bin/env bash
set -euo pipefail

if ! command -v rg >/dev/null 2>&1; then
    echo "ripgrep not found. Install ripgrep and rerun this audit." >&2
    exit 127
fi

assert_no_matches() {
    local label="$1"
    local pattern="$2"
    shift 2

    local matches
    if matches=$(rg -n "$pattern" "$@" 2>/dev/null); then
        echo "Phase 0/1 audit failed: ${label}" >&2
        echo "${matches}" >&2
        exit 1
    fi
}

assert_only_allowed_matches() {
    local label="$1"
    local pattern="$2"
    shift 2
    local -a allowed=("$@")

    local matches
    matches=$(
        rg --with-filename --no-line-number "${pattern}" packages cli kedo_js bundler \
            --glob '*.rs' --glob '!target/**' 2>/dev/null || true
    )

    local unexpected="${matches}"
    for allowed_match in "${allowed[@]}"; do
        unexpected=$(printf '%s\n' "${unexpected}" | grep -Fxv "${allowed_match}" || true)
    done
    unexpected=$(printf '%s\n' "${unexpected}" | sed '/^$/d')

    if [ -n "${unexpected}" ]; then
        echo "Phase 0/1 audit failed: ${label}" >&2
        echo "${unexpected}" >&2
        exit 1
    fi
}

assert_no_stale_public_surface_targets() {
    local -a targets=(
        Cargo.toml
        README.md
        Makefile
        bundler
        cli
        docs
        kedo_js
        packages
        scripts
        tests/manual
        tests/performance
        tests/security
        tests/types
        types
    )

    if [ -d .github/workflows ]; then
        targets+=(.github/workflows)
    fi

    if [ -d build/@std/dist ]; then
        targets+=(build/@std/dist)
    fi

    local stale_version_pattern='(^|[^0-9.])('"0"'\.'"1"'\.'"0"'|'"0"'\.'"0"'\.'"1"')([^0-9.]|$)'
    local stale_user_path_pattern='/'"Users"'/'
    local stale_public_surface_pattern="${stale_version_pattern}|${stale_user_path_pattern}"

    assert_no_matches \
        "public release surfaces must not advertise stale versions or absolute user paths" \
        "${stale_public_surface_pattern}" \
        "${targets[@]}" --glob '!Cargo.lock' --glob '!target/**' --glob '!node_modules/**'
}

assert_no_release_panic_boundaries() {
    local matches
    matches=$(
        rg --files packages cli kedo_js bundler \
            --glob '*.rs' \
            --glob '!target/**' \
            --glob '!build/**' \
            --glob '!**/tests/**' \
            --glob '!**/benches/**' |
            xargs awk '
                FNR == 1 { in_tests = 0 }
                /^[[:space:]]*#\[cfg\(test\)\]/ { in_tests = 1 }
                !in_tests && /unwrap\(|expect\(|panic!|todo!|unreachable!|assert!\(|assert_eq!\(|assert_ne!\(/ {
                    print FILENAME ":" FNR ":" $0
                }
            '
    )

    if [ -n "${matches}" ]; then
        echo "Phase 0/1 audit failed: release paths must not panic" >&2
        echo "${matches}" >&2
        exit 1
    fi
}

assert_no_stale_public_surface_targets

assert_no_matches \
    "JavaScriptCore context must not be shared with Arc" \
    'Arc<\s*JSContext' \
    packages cli kedo_js bundler --glob '*.rs' --glob '!target/**'

assert_no_release_panic_boundaries

assert_no_matches \
    "manual JavaScriptCore protection must use RAII wrappers" \
    '\.protect\(|\.unprotect\(|JSValueProtect|JSValueUnprotect' \
    packages cli kedo_js bundler --glob '*.rs' --glob '!target/**'

assert_no_matches \
    "typed-array byte ownership must use explicit owned/copied APIs" \
    'ManuallyDrop|with_bytes_no_copy|bytes_from_value|\.bytes\(\)\?|JSTypedArray::with_bytes\(' \
    packages cli kedo_js bundler --glob '*.rs' --glob '!target/**'

assert_no_matches \
    "raw private-data restore helper must remain private" \
    'pub use utils::restore_private_data|pub fn restore_private_data|kedo_utils::restore_private_data' \
    packages cli kedo_js bundler docs --glob '*.rs' --glob '*.md' --glob '!target/**'

assert_no_matches \
    "timer paths must not panic or index unchecked arguments" \
    'expect\(|unwrap\(|panic!|todo!|unreachable!|args\[[0-9]+\]|args\[[0-9]+\.\.' \
    packages/kedo_std/timer_queue.rs packages/kedo_timers/timers.rs

assert_no_matches \
    "stale commented web/filesystem panic blocks must stay removed" \
    'expect\(|unwrap\(|panic!|todo!|unreachable!|assert!\(' \
    packages/kedo_web/http/url_module.rs packages/kedo_fs/file_dir.rs

assert_only_allowed_matches \
    "legacy callback ABI shapes must not return outside rust-jsc macro hooks" \
    'fn [A-Za-z0-9_]+\(\s*(ctx|context):\s*JSContext|fn [A-Za-z0-9_]+\(\s*&?JSContext|_ctx: JSContext|ctx: JSContext|arguments: &\[JSValue\]|args: &\[JSValue\]' \
    'packages/kedo_core/modules.rs:        ctx: JSContext,' \
    'packages/kedo_core/modules.rs:    fn import_meta_properties(ctx: JSContext, key: String) -> JSResult<Option<JSObject>> {' \
    'packages/kedo_web/http/url_record.rs:        ctx: JSContext,' \
    'packages/kedo_runtime/src/runtime.rs:    fn uncaught_exception(_ctx: JSContext, _filename: JSString, exception: JSValue) {' \
    'packages/kedo_runtime/src/runtime.rs:    fn uncaught_exception_event_loop(_ctx: JSContext, exception: JSValue) {'

legacy_text_targets=(kedo_js packages types)
if [ -d build/@std/dist ]; then
    legacy_text_targets+=(build/@std/dist)
fi

assert_no_matches \
    "legacy text encoder spelling must not return" \
    'UFT8Encoding' \
    "${legacy_text_targets[@]}" --glob '!target/**'

echo "Phase 0/1 audit sweeps passed."
