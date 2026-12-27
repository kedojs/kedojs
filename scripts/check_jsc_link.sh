#!/usr/bin/env bash
set -euo pipefail

mode="${RUST_JSC_BUILD_MODE:-download}"
script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/.." && pwd)"
default_static_lib_dir="$(cd "${repo_root}/.." && pwd)/rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib"

fail() {
    printf 'JavaScriptCore link preflight failed: %s\n' "$1" >&2
    exit 1
}

check_static_lib_dir() {
    local lib_dir="$1"

    if [[ -z "$lib_dir" ]]; then
        fail "RUST_JSC_LIB_DIR is required for a local static linked run"
    fi

    if [[ ! -d "$lib_dir" ]]; then
        fail "RUST_JSC_LIB_DIR does not exist: $lib_dir"
    fi

    local missing=()
    for lib in libJavaScriptCore.a libWTF.a libbmalloc.a; do
        if [[ ! -f "$lib_dir/$lib" ]]; then
            missing+=("$lib")
        fi
    done

    if (( ${#missing[@]} > 0 )); then
        fail "missing static archive(s) in $lib_dir: ${missing[*]}"
    fi
}

check_static_archive() {
    local archive="$1"

    if [[ -z "$archive" ]]; then
        fail "RUST_JSC_ARCHIVE is empty"
    fi

    if [[ "$archive" == http://* || "$archive" == https://* ]]; then
        fail "remote RUST_JSC_ARCHIVE cannot be validated offline: $archive"
    fi

    archive="${archive#file://}"
    if [[ ! -f "$archive" ]]; then
        fail "RUST_JSC_ARCHIVE does not exist: $archive"
    fi
}

check_source_prereqs() {
    local required_commands=(cmake perl python3 ruby bison flex file)
    local missing=()
    for command in "${required_commands[@]}"; do
        if ! command -v "$command" >/dev/null 2>&1; then
            missing+=("$command")
        fi
    done

    if (( ${#missing[@]} > 0 )); then
        fail "RUST_JSC_BUILD_MODE=source requires missing WebKit build tool(s): ${missing[*]}"
    fi

    if ! command -v ninja >/dev/null 2>&1 && ! command -v ninja-build >/dev/null 2>&1; then
        fail "RUST_JSC_BUILD_MODE=source requires ninja or ninja-build"
    fi

    if command -v ruby >/dev/null 2>&1 && ! ruby -e 'major, minor = RUBY_VERSION.split(".").map(&:to_i); exit(major > 2 || (major == 2 && minor >= 5) ? 0 : 1)' >/dev/null 2>&1; then
        fail "RUST_JSC_BUILD_MODE=source requires Ruby 2.5 or higher"
    fi

    local webkit_dir="${RUST_JSC_WEBKIT_DIR:-${repo_root}/../rust-jsc/WebKit}"
    if [[ ! -d "$webkit_dir/Tools" ]]; then
        fail "RUST_JSC_BUILD_MODE=source requires the rust-jsc WebKit checkout at $webkit_dir"
    fi
}

case "$mode" in
    download | auto | custom | static | archive)
        if [[ -n "${RUST_JSC_ARCHIVE:-}" ]]; then
            check_static_archive "$RUST_JSC_ARCHIVE"
        else
            lib_dir="${RUST_JSC_LIB_DIR:-${RUST_JSC_CUSTOM_BUILD_PATH:-}}"
            if [[ -z "$lib_dir" && -d "$default_static_lib_dir" ]]; then
                lib_dir="$default_static_lib_dir"
            fi

            if [[ -z "$lib_dir" ]]; then
                fail "set RUST_JSC_LIB_DIR to the rust-jsc static lib directory or RUST_JSC_ARCHIVE to a local archive before linked runtime validation. Build the default static libs with: make -C ../rust-jsc build-jsc-static"
            fi

            check_static_lib_dir "$lib_dir"
        fi
        ;;
    source)
        check_source_prereqs
        ;;
    system | framework)
        fail "KedoJS does not support system JavaScriptCore/CoreGTK. Use rust-jsc's static build: RUST_JSC_BUILD_MODE=download RUST_JSC_LIB_DIR=${default_static_lib_dir}"
        ;;
    *)
        fail "unsupported RUST_JSC_BUILD_MODE=$mode; expected download or source"
        ;;
esac

printf 'JavaScriptCore link preflight passed for RUST_JSC_BUILD_MODE=%s\n' "$mode"
