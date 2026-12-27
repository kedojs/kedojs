# KedoJS Benchmark Workloads

These are the minimum workload templates for the 0.5.0 performance baseline.
The first linked JavaScriptCore run should record artifacts under
`perf/<date>-baseline/` using these names. Until those artifacts exist, KedoJS
has benchmark infrastructure only, not performance evidence.

| Workload | Measurable question | Command template | Artifact path |
| --- | --- | --- | --- |
| Startup | How long from process launch to first JavaScript statement? | `RESULTS_DIR='perf/<run>/hyperfine' bash scripts/bench.sh startup` | `perf/<run>/hyperfine/startup.{json,md}` |
| Eval | How much host overhead appears in repeated script evaluation? | `RESULTS_DIR='perf/<run>/hyperfine' bash scripts/bench.sh eval` | `perf/<run>/hyperfine/eval.{json,md}` |
| Module load | How long to resolve, fetch, and evaluate a local ESM graph? | `RESULTS_DIR='perf/<run>/hyperfine' bash scripts/bench.sh module` | `perf/<run>/hyperfine/module-load.{json,md}` |
| Timer queue | What are add, clear, poll, and empty-check costs for runtime timers? | `cargo bench -p kedo_std --bench timer_bench` | `perf/<run>/criterion/timer_bench.stdout` plus `target/criterion/` |
| Fetch client | What are local loopback HTTP request latencies and body-read costs? | `RESULTS_DIR='perf/<run>/hyperfine' bash scripts/bench.sh fetch` | `perf/<run>/hyperfine/fetch-local.{json,md}` |
| HTTP server | What are requests/sec, p50, p95, p99, memory, and saturation behavior for a fixed loopback response? | `RESULTS_DIR='perf/<run>/hyperfine' HTTP_BENCH_REQUESTS=1000 HTTP_BENCH_CONCURRENCY=16 bash scripts/bench.sh http-server` | `perf/<run>/hyperfine/http-server.{json,log}` and `perf/<run>/profiles/http-server.*` |
| Streams | What are enqueue/read throughput, pipe throughput, allocation count, and backpressure behavior? | `RESULTS_DIR='perf/<run>/hyperfine' bash scripts/bench.sh streams` | `perf/<run>/hyperfine/streams.{json,md}` |
| File I/O | How do small and large sync/async read/write paths behave with warm and cold OS cache? | `RESULTS_DIR='perf/<run>/hyperfine' bash scripts/bench.sh filesystem` | `perf/<run>/hyperfine/filesystem*.{json,md}` |
| Callback overhead | What is JS-to-native callback overhead for stable argument and return shapes? | `RESULTS_DIR='perf/<run>/hyperfine' bash scripts/bench.sh callback` | `perf/<run>/hyperfine/callback.{json,md}` |
| Memory | What are RSS, peak heap, total allocations, and hot allocation sites? | `bash scripts/profile.sh dhat ./tests/performance/benchmark.js` | `perf/<run>/profiles/dhat-heap.json` |

## Required Run Notes

Every workload run must record:

- command line,
- git commit and dirty-state note,
- OS, CPU, memory, target triple, Rust version, Cargo version,
- `RUST_JSC_BUILD_MODE`, `RUST_JSC_LIB_DIR`, and `RUST_JSC_ARCHIVE` when
  relevant,
- release/profile flags, especially frame-pointer settings,
- warmup, sample count, measurement duration, payload size, concurrency, and
  network target,
- raw output path,
- profiler artifact path when making an engineering or release-grade claim.

Run `make perf-preflight` before recording a baseline. It verifies the
benchmark script, environment script, and required JS fixture paths without
requiring linked KedoJS execution.
