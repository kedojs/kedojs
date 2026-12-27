# 2026-06-05 Baseline

Status: artifact layout only. No runtime timing numbers are recorded here yet.

Reason: the current local KedoJS execution path is still blocked before
JavaScript starts because no rust-jsc static JavaScriptCore link artifact is
available for KedoJS at
`../rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib`, and this
host is missing `bison`, `flex`, and Ruby 2.5 or newer for
`make build-rust-jsc-static`. `hyperfine` is available locally, but benchmark
execution still stops at static JavaScriptCore preflight.

Use this directory for the first exploratory baseline once the linked runtime
can execute:

```bash
run_id="2026-06-05-baseline"
mkdir -p "perf/${run_id}/"{env,logs,criterion,hyperfine,profiles,notes}
bash scripts/perf_env.sh > "perf/${run_id}/env/ENVIRONMENT.md"
make perf-preflight
RUSTFLAGS='-Cforce-frame-pointers=yes' make release
RESULTS_DIR="perf/${run_id}/hyperfine" bash scripts/bench.sh all
RESULTS_DIR="perf/${run_id}/hyperfine" bash scripts/bench.sh http-server
cargo bench -p kedo_std --bench timer_bench
cargo bench -p kedo_std --bench channel_bench
```

After the run, copy or move raw profiler outputs such as `flamegraph.svg`,
`dhat-heap.json`, `.trace` bundles, and `perf.data` into `profiles/`, then
summarize findings in `notes/findings.md`.
