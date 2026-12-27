#!/usr/bin/env bash
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo_root="$(cd "${script_dir}/.." && pwd)"
cd "$repo_root"

fail() {
    printf 'Release target check failed: %s\n' "$1" >&2
    exit 1
}

if ! command -v rg >/dev/null 2>&1; then
    fail "ripgrep not found. Install ripgrep and rerun this check."
fi

workspace_version="$(
    awk '
        /^\[workspace\.package\]/ { in_workspace_package = 1; next }
        /^\[/ { in_workspace_package = 0 }
        in_workspace_package && /^[[:space:]]*version[[:space:]]*=/ {
            gsub(/"/, "", $3)
            print $3
            exit
        }
    ' Cargo.toml
)"

if [[ -z "$workspace_version" ]]; then
    fail "could not read [workspace.package] version from Cargo.toml"
fi

case "$workspace_version" in
    *[!0-9.]* | .* | *. | *..*)
        fail "workspace version is not a plain dotted numeric version: $workspace_version"
        ;;
esac

if ! rg -q '^rust_jsc[[:space:]]*=[[:space:]]*\{[[:space:]]*path[[:space:]]*=[[:space:]]*"\.\./rust-jsc"[[:space:]]*\}' Cargo.toml; then
    fail "workspace rust_jsc dependency must point at ../rust-jsc for the local 0.5.0 hardening target"
fi

while IFS= read -r manifest; do
    if rg -q '^version[[:space:]]*=' "$manifest"; then
        fail "$manifest hardcodes a package version; use version.workspace = true"
    fi

    if ! rg -q '^version\.workspace[[:space:]]*=[[:space:]]*true$' "$manifest"; then
        fail "$manifest must inherit [workspace.package] version"
    fi
done < <(rg --files -g 'Cargo.toml' packages cli kedo_js bundler | sort)

if rg -n '^[[:space:]]*version[[:space:]]*=[[:space:]]*"[0-9]+\.[0-9]+\.[0-9]+"' cli/main.rs kedo_js/main.rs >/dev/null; then
    fail "CLI command metadata must derive version from Cargo instead of hardcoding it"
fi

if ! rg -F "$workspace_version" README.md >/dev/null; then
    fail "README.md does not mention workspace release target $workspace_version"
fi

if ! rg -F "$workspace_version" docs/RELEASE_HARDENING.md >/dev/null; then
    fail "docs/RELEASE_HARDENING.md does not mention workspace release target $workspace_version"
fi

printf 'Release target check passed for KedoJS %s.\n' "$workspace_version"
