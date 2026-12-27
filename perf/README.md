# KedoJS Performance Artifacts

This directory is the repository-owned location for KedoJS benchmark and
profiling evidence. It exists to keep performance work reproducible and to
prevent unsupported speed claims.

Performance claims require artifacts. A code change can be performance-oriented
without being a proven speedup until the same workload is measured before and
after the change with environment notes and profiler evidence.

## Evidence Levels

| Level | Required evidence | Allowed language |
| --- | --- | --- |
| Exploratory | One local run, command line, environment notes, raw output path. | "This run suggests..." |
| Engineering | Frozen workload, repeated runs, environment notes, and at least one profiler artifact explaining the result. | "This workload improved/regressed by..." |
| Release-grade | Same workload across baseline and candidate, controlled environment, statistics, profiler explanation, and artifact paths. | Public release claim for that workload only. |

## Layout

Use one directory per benchmark run:

```text
perf/
  README.md
  workloads.md
  templates/
    ENVIRONMENT.md
    RUN.md
  YYYY-MM-DD-baseline/
    README.md
    env/
      ENVIRONMENT.md
    logs/
      build-release.log
    criterion/
      *.stdout
      target-criterion-path.txt
    hyperfine/
      *.json
      *.md
    profiles/
      *.svg
      *.trace
      perf.data
      dhat-heap.json
    notes/
      findings.md
```

`target/criterion/` remains Criterion's generated report directory. When a run
is recorded, store the raw command output and the path to the generated
Criterion report under the run directory.

## New Run Checklist

```bash
run_id="$(date -u +%F)-baseline"
mkdir -p "perf/${run_id}/"{env,logs,criterion,hyperfine,profiles,notes}
bash scripts/perf_env.sh > "perf/${run_id}/env/ENVIRONMENT.md"
```

Before interpreting numbers:

1. Freeze the workload input, payload sizes, concurrency, warmup, measurement
   duration, target triple, JSC build mode, and runtime flags.
2. Run `make perf-preflight` to verify that benchmark scripts, profiling
   helpers, and required fixtures exist and parse.
3. Build the release binary with frame pointers when profiling:
   `RUSTFLAGS='-Cforce-frame-pointers=yes' make release`.
4. Store raw output and profiler files in the run directory.
5. Record whether the run is exploratory, engineering, or release-grade.
6. Do not compare against Bun, Deno, or Node unless every runtime uses the same
   workload, warmup, network target, filesystem state, and host environment.

## Command Entry Points

Rust microbenchmarks:

```bash
cargo bench -p kedo_std --bench timer_bench
cargo bench -p kedo_std --bench channel_bench
cargo bench -p kedo_core --bench class_table_bench
```

End-to-end hyperfine suite:

```bash
make perf-preflight
RESULTS_DIR="perf/${run_id}/hyperfine" bash scripts/bench.sh all
RESULTS_DIR="perf/${run_id}/hyperfine" bash scripts/bench.sh http-server
```

Profiles:

```bash
bash scripts/profile.sh flamegraph ./tests/performance/benchmark.js
bash scripts/profile.sh samply ./tests/performance/benchmark.js
bash scripts/profile.sh dhat ./tests/performance/benchmark.js
make perf-stat file=./tests/performance/benchmark.js
make perf-branch file=./tests/performance/benchmark.js
make perf-cache file=./tests/performance/benchmark.js
```

See `perf/workloads.md` for the required 0.5.0 workload matrix.
