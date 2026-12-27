# KedoJS 0.5.0 Release Hardening Checklist

This checklist is required before calling KedoJS `0.5.0` production-grade. It
does not replace `../docs/kedo-master-plan.md`; it is the local operator-facing
checklist for the KedoJS workspace.

## Required Commands

Run from `kedojs/` unless noted otherwise.

```bash
cargo fmt --all -- --check
PATH="$HOME/.cargo/bin:$PATH" make bundle-std
make build-rust-jsc-static
RUST_JSC_BUILD_MODE=download \
RUST_JSC_LIB_DIR="$PWD/../rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib" \
cargo check --workspace --all-targets
RUST_JSC_BUILD_MODE=download \
RUST_JSC_LIB_DIR="$PWD/../rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib" \
cargo clippy --workspace --all-targets --no-deps
make release-target-check
make audit-phase01
make jsc-preflight
make perf-preflight
make wpt-preflight
for script in scripts/performance.sh scripts/bench.sh scripts/profile.sh scripts/perf_env.sh; do bash -n "$script"; done
bash scripts/perf_env.sh
git -C .. diff --check
git diff --check
```

Linked JavaScriptCore validation remains mandatory before release:

```bash
RUST_JSC_BUILD_MODE=download \
RUST_JSC_LIB_DIR="$PWD/../rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib" \
bash scripts/check_jsc_link.sh

RUST_JSC_BUILD_MODE=download \
RUST_JSC_LIB_DIR="$PWD/../rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib" \
cargo test --workspace

RUST_JSC_BUILD_MODE=download \
RUST_JSC_LIB_DIR="$PWD/../rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib" \
python3 scripts/wpt_smoke.py

RUST_JSC_BUILD_MODE=download \
RUST_JSC_LIB_DIR="$PWD/../rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib" \
make security-smoke
```

## Gates

| Gate | Requirement | Evidence |
| --- | --- | --- |
| Dependency | `rust_jsc` points to the intended local candidate or release pin. | `cargo metadata --format-version 1` and manifest review. |
| Release target | Workspace member manifests inherit the workspace version, CLI/std-builder version metadata derives from Cargo, the local rust-jsc dependency points at `../rust-jsc`, and public release surfaces do not advertise legacy prerelease targets or local absolute user-home paths. | `make release-target-check` and `make audit-phase01`. |
| Formatting | Rust and generated std-library sources are current. | `cargo fmt`, `make bundle-std`. |
| Static checks | Workspace check and clippy pass for all targets. | `cargo check`, `cargo clippy`. |
| Panic boundary | Release-path callbacks, host ops, module hooks, timers, async completions, and finalizers do not panic across JavaScriptCore. | `make audit-phase01` plus focused tests. |
| FFI safety | Unsafe/private-data/protected-value ownership has a documented invariant and lifecycle test plan. | `make audit-phase01` and `docs/SAFETY_AND_PERFORMANCE_REPORT.md`. |
| JSC linking | Linked runtime validation starts only after the rust-jsc static JavaScriptCore artifact is present and linkable. CoreGTK/system JavaScriptCore is unsupported for KedoJS. | `make build-rust-jsc-static` plus `make jsc-preflight`. |
| WPT smoke | At least one Streams and one Fetch smoke fixture validates, prepares, and runs under linked KedoJS. | `make wpt-preflight` plus linked `make wpt-smoke` output. |
| Security defaults | TLS, server binding, filesystem, process/env, network, and TCP defaults are documented and tested or explicitly blocked. | `docs/SECURITY_DEFAULTS.md` plus smoke results. |
| Performance evidence | Baseline workloads have artifact paths and no release claim is made without release-grade evidence. | `make perf-preflight`, CI `performance-preflight`, `perf/<date>-baseline/`, and `docs/PERFORMANCE_TOOLING.md`. |
| CI | CI mirrors the local gates and blocks failures. | `.github/workflows/ci.yml` run. |

## Release Claim Rules

- Do not claim WHATWG compliance for an API without WPT pass/fail/skip evidence.
- Do not claim performance wins without same-workload baseline and candidate
  artifacts, environment notes, and profiler explanation.
- Do not call filesystem, process/env, child-process, network, TCP, TLS, or
  server APIs stable until their security-default row is documented and smoke
  tested.
- Do not use `RUST_JSC_BUILD_MODE=system`, CoreGTK, or any stock
  JavaScriptCore package as KedoJS validation evidence. KedoJS requires the
  rust-jsc static JavaScriptCore fork.

## Current Blockers

- Linked KedoJS runtime tests are blocked until the local rust-jsc static
  JavaScriptCore artifact exists at
  `../rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib` or an
  explicit local `RUST_JSC_ARCHIVE` is provided.
- On this host, `make build-rust-jsc-static` cannot complete yet because WebKit
  build tools are missing: `bison`, `flex`, and Ruby 2.5 or newer. Install the
  static build dependencies from `../rust-jsc/Dockerfile`, then run
  `make build-rust-jsc-static` and `make jsc-preflight`.
- `make wpt-preflight` validates the seven-case WPT smoke manifest, source
  coverage, generated ledger, and generated fixtures locally, but linked WPT
  execution is blocked until KedoJS links successfully.
- Security smoke tests for JS-boundary TLS rejection and server binding are
  wired through `make security-smoke`, but local execution is blocked until
  KedoJS links successfully.
- Performance baseline directories, command templates, and CI workload
  preflight exist, but measured baseline artifacts are not recorded yet.
