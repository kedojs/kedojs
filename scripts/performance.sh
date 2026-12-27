#!/usr/bin/env bash
# Compatibility entry point for the legacy performance script name.
#
# The maintained end-to-end benchmark runner is scripts/bench.sh. Keep this
# wrapper so older docs, shell history, and local workflows do not bypass the
# current preflight, category handling, and RESULTS_DIR artifact support.
set -euo pipefail

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

exec bash "${script_dir}/bench.sh" "$@"
