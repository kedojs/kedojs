# KedoJS Performance Tooling Guide

## Architecture Overview

```
┌─────────────────────────────────────────────────────────┐
│                 Performance Tooling Stack                │
├────────────────┬────────────────┬────────────────────────┤
│  Level         │  Tool          │  What It Measures      │
├────────────────┼────────────────┼────────────────────────┤
│  Micro (Rust)  │  criterion     │  Function latency,     │
│                │                │  throughput, regression │
├────────────────┼────────────────┼────────────────────────┤
│  Macro (E2E)   │  hyperfine     │  Script execution time │
│                │                │  vs Deno/Bun/Node      │
├────────────────┼────────────────┼────────────────────────┤
│  Memory        │  dhat          │  Heap allocs, bytes,   │
│                │                │  peak RSS, leak detect  │
├────────────────┼────────────────┼────────────────────────┤
│  CPU Profile   │  flamegraph    │  Hot functions,        │
│                │                │  call stack depth      │
├────────────────┼────────────────┼────────────────────────┤
│  CPU Counters  │  samply        │  CPU profile with      │
│  (macOS)       │  Instruments   │  source-level detail   │
├────────────────┼────────────────┼────────────────────────┤
│  CPU Counters  │  perf stat     │  IPC, branch misses,   │
│  (Linux)       │  perf record   │  cache misses          │
├────────────────┼────────────────┼────────────────────────┤
│  Cache         │  perf/cachegrind│ L1/L2/LLC misses      │
├────────────────┼────────────────┼────────────────────────┤
│  Branch        │  perf record   │  Branch mispredictions │
├────────────────┴────────────────┴────────────────────────┤
│  Visualization: samply (Firefox Profiler UI), flamegraph │
└─────────────────────────────────────────────────────────┘
```

## Directory Structure

```
packages/kedo_std/benches/      # Criterion micro-benchmarks
  channel_bench.rs              #   BoundedBufferChannel, UnboundedBufferChannel
  timer_bench.rs                #   TimerQueue add/clear/poll/is_empty
packages/kedo_core/benches/
  class_table_bench.rs          #   ClassTable (FxHashMap) insert/get/contains
packages/kedo_std/tests/
  stream_ops.rs                 #   Stream channel integration tests (20 tests)
scripts/
  performance.sh                # Legacy compatibility wrapper around bench.sh
  bench.sh                      # E2E perf suite runner (categorized, RESULTS_DIR-aware)
  http_load.py                  # HTTP server load driver with JSON latency output
  check_perf_workloads.sh       # Fixture and script preflight for benchmark matrix
  profile.sh                    # Profiling helpers (samply, flamegraph, dhat, etc.)
  perf_env.sh                   # Markdown environment capture for benchmark runs
tests/
  performance/                  # JS benchmark scripts for E2E
perf/
  README.md                     # Artifact layout and evidence levels
  workloads.md                  # 0.5.0 workload matrix and artifact paths
  templates/                    # Environment and run-note templates
```

---

## Quick Reference

### Run All Benchmarks
```bash
make bench                      # Criterion micro-benchmarks
make bench-compare              # A/B comparison vs baseline
make perf-preflight             # Verify E2E/profiling fixtures and scripts
make bench-e2e                  # Hyperfine end-to-end
make bench-e2e-server           # Kedo HTTP server load workload
bash scripts/perf_env.sh        # Capture benchmark environment as Markdown
```

### Profiling
```bash
make flamegraph file=./tests/performance/benchmark.js
make profile-samply file=./tests/performance/benchmark.js
make profile-instruments file=./tests/performance/benchmark.js
bash scripts/profile.sh --help
```

### Memory Analysis
```bash
make dhat file=./tests/performance/benchmark.js
```

### CPU Counters (Linux only)
```bash
make perf-stat file=./tests/performance/benchmark.js
make perf-branch file=./tests/performance/benchmark.js
make perf-cache file=./tests/performance/benchmark.js
```

`make perf-preflight` verifies that these Makefile entry points remain present
without running the profilers or requiring a linked KedoJS binary.

---

## Tool Setup

### 1. Criterion (Rust micro-benchmarks)

**Why criterion over built-in `#[bench]`:**
- Statistical analysis with confidence intervals
- Automatic regression detection
- HTML reports with graphs
- Stable Rust (no nightly required)
- `critcmp` for A/B comparisons across git commits

**Install:**
```bash
cargo install critcmp
```

**Run:**
```bash
cargo bench --package kedo_std   # Run kedo_std benchmarks
cargo bench                      # Run all benchmarks
cargo bench -- --save-baseline main  # Save baseline
cargo bench -- --save-baseline feature  # Save feature branch
critcmp main feature             # Compare
```

### 2. dhat (Heap profiling)

**Why dhat:**
- Zero-overhead when feature is disabled
- Per-allocation-site tracking
- Peak memory, total bytes, allocation count
- Viewer at https://nnethercote.github.io/dh_view/dh_view.html

**Run:**
```bash
cargo run --manifest-path ./cli/Cargo.toml --features dhat-heap -- run ./tests/performance/benchmark.js
# Opens dhat-heap.json for analysis
```

### 3. Flamegraph

**Why flamegraph:**
- Visual call-stack profiling
- Identifies hottest code paths
- Already in Makefile (`make flamegraph`)

**Install:**
```bash
cargo install flamegraph
```

**Run:**
```bash
make flamegraph file=./tests/performance/benchmark.js
```

### 4. Samply (macOS/Linux profiler → Firefox Profiler UI)

**Why samply:**
- Beautiful interactive UI (Firefox Profiler)
- Source-level annotation
- Call tree, flame chart, timeline
- Works on macOS without root (unlike perf)

**Install:**
```bash
cargo install samply
```

**Run:**
```bash
make profile-samply file=./tests/performance/benchmark.js
# Opens Firefox Profiler automatically
```

### 5. perf (Linux only — CPU counters)

**Why perf:**
- Hardware performance counter access
- Branch mispredictions, cache misses, IPC
- `samply import perf.data` for visualization

**Run:**
```bash
# Overall stats
perf stat ./target/release/kedo run ./tests/performance/benchmark.js

# Branch mispredictions
perf record -F max -e branch-misses ./target/release/kedo run ./tests/performance/benchmark.js
samply import perf.data

# Cache misses  
perf record -F max -e L1-dcache-load-misses ./target/release/kedo run ./tests/performance/benchmark.js
samply import perf.data

# Full CPU profile
perf record -F max -e cycles,instructions ./target/release/kedo run ./tests/performance/benchmark.js
samply import perf.data
```

### 6. Instruments (macOS only)

**Why Instruments:**
- Apple Silicon native counters
- CPU Counters template for L1/L2 cache misses
- Allocations template for heap tracking
- Time Profiler for sampling

**Run:**
```bash
# CPU Time Profiler
xcrun xctrace record --template 'Time Profiler' --launch ./target/release/kedo run ./tests/performance/benchmark.js

# CPU Counters (cache misses, IPC)
xcrun xctrace record --template 'Counters' --launch ./target/release/kedo run ./tests/performance/benchmark.js

# Allocations
xcrun xctrace record --template 'Allocations' --launch ./target/release/kedo run ./tests/performance/benchmark.js
```

### 7. Hyperfine (End-to-end comparison)

**Why hyperfine:**
- Statistical comparison across runtimes
- Warmup runs, min-runs, export to JSON
- `scripts/bench.sh` is the maintained runner; `scripts/performance.sh` is a
  compatibility wrapper around it.

**Run:**
```bash
make bench-e2e                  # Full E2E suite
make bench-e2e-fetch            # Fetch-specific
make bench-e2e-streams          # Streams-specific
RESULTS_DIR=perf/$(date -u +%F)-baseline/hyperfine bash scripts/bench.sh all
```

---

## Benchmark Targets

### What We Benchmark and Why

| Component | Why It Matters | Metric |
|-----------|---------------|--------|
| `BoundedBufferChannel` | Every stream read/write goes through this | Throughput (ops/sec) |
| `UnboundedBufferChannel` | HTTP request event delivery | Throughput (ops/sec) |
| `ClassTable::get` | Called on every JS→Rust callback | Latency (ns) |
| `ClassTable::insert` | Called at startup for 13 classes | Latency (ns) |
| `TimerQueue::add_timer` | Every setTimeout/setInterval | Latency (ns) |
| `TimerQueue::poll_timers` | Every event loop tick | Latency (ns) |
| `FetchClient::execute` | HTTP request construction | Latency (ns) |
| `HttpServerBuilder::bind` | Server startup | Latency (ms) |

### A/B Comparison Workflow

```bash
# 1. Save baseline on main branch
git checkout main
make release
cargo bench -- --save-baseline main

# 2. Make changes on feature branch
git checkout feature/optimization
make release
cargo bench -- --save-baseline feature

# 3. Compare
critcmp main feature
# Shows: benchmark name, main time, feature time, % change
```

---

## Release Profile

The release profile must be uncommented and properly configured for meaningful benchmarks:

```toml
[profile.release]
opt-level = 3
lto = true
strip = true
debug = false
overflow-checks = false
panic = "abort"
codegen-units = 1

[profile.bench]
inherits = "release"
debug = true     # Needed for flamegraph/samply source annotation
strip = false
```
