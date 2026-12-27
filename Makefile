# Run: make [target] [file=filename]
# How to run test for a module: make test-module module=text_encoding::tests
RUST_JSC_BUILD_MODE ?= download
RUST_JSC_LIB_DIR ?= $(abspath ../rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib)

run:
	(RUST_BACKTRACE=1 cargo run --manifest-path ./cli/Cargo.toml -- run $(file))

flamegraph:
	(RUSTFLAGS='-Cforce-frame-pointers=yes' cargo flamegraph --root --bin kedo -- run $(file))

bundle:
	(cargo run --manifest-path ./cli/Cargo.toml -- bundle --output=$(output) --entry=$(entry) --minify)

bundle-std:
	(cargo run --manifest-path ./kedo_js/Cargo.toml -- bundle --output=build/@std/dist --minify)

build:
	(cargo build --manifest-path ./cli/Cargo.toml)

release:
	(RUSTFLAGS='-Cforce-frame-pointers=yes' cargo build --release --manifest-path ./cli/Cargo.toml)

build-lib:
	(cargo build)

lib-release:
	(cargo build --release)

test:
	(cargo test)

test-module:
	(cargo test --package kedo_core --lib -- modules::$(module) --show-output)

wpt-smoke:
	(RUST_JSC_BUILD_MODE=$(RUST_JSC_BUILD_MODE) RUST_JSC_LIB_DIR="$(RUST_JSC_LIB_DIR)" bash scripts/check_jsc_link.sh)
	(RUST_JSC_BUILD_MODE=$(RUST_JSC_BUILD_MODE) RUST_JSC_LIB_DIR="$(RUST_JSC_LIB_DIR)" python3 scripts/wpt_smoke.py)

wpt-preflight:
	python3 -c 'from pathlib import Path; compile(Path("scripts/wpt_smoke.py").read_text(encoding="utf-8"), "scripts/wpt_smoke.py", "exec")'
	python3 scripts/wpt_smoke.py --validate-only --write-ledger tests/wpt/SMOKE_LEDGER.md
	python3 scripts/wpt_smoke.py --list
	python3 scripts/wpt_smoke.py --prepare-only

security-smoke:
	(RUST_JSC_BUILD_MODE=$(RUST_JSC_BUILD_MODE) RUST_JSC_LIB_DIR="$(RUST_JSC_LIB_DIR)" bash scripts/check_jsc_link.sh)
	$(MAKE) bundle-std
	(RUST_JSC_BUILD_MODE=$(RUST_JSC_BUILD_MODE) RUST_JSC_LIB_DIR="$(RUST_JSC_LIB_DIR)" cargo run --manifest-path ./cli/Cargo.toml -- test tests/security --timeout 10000)

jsc-preflight:
	RUST_JSC_BUILD_MODE=$(RUST_JSC_BUILD_MODE) RUST_JSC_LIB_DIR="$(RUST_JSC_LIB_DIR)" bash scripts/check_jsc_link.sh

build-rust-jsc-static:
	$(MAKE) -C ../rust-jsc build-jsc-static

check-types:
	bash scripts/check_types.sh

release-target-check:
	bash scripts/check_release_target.sh

audit-phase01:
	bash scripts/check_release_target.sh
	bash scripts/audit_phase01.sh

perf-preflight:
	bash scripts/check_perf_workloads.sh

## Example: make bench-server req=1000 conc=10 port=8080
bench-server:
	@for i in $$(seq 1 $(times)); do \
		echo "Running benchmark test $$i of $(times)"; \
		ab -n $(req) -c $(conc) -T 'application/json' 'http://0.0.0.0:$(port)/'; \
	done

## run javascript file
bench-script:
	@for i in $$(seq 1 $(times)); do \
		echo "Running benchmark test $$i of $(times)"; \
		(RUST_BACKTRACE=1 cargo run --manifest-path ./cli/Cargo.toml -- run $(file)); \
	done

# ========================== Performance Tooling ==========================

## Criterion micro-benchmarks — run all
bench:
	cargo bench --workspace

## Criterion benchmarks for a specific package
## Example: make bench-pkg pkg=kedo_std
bench-pkg:
	cargo bench --package $(pkg)

## Save a criterion baseline for A/B comparison
## Example: make bench-save name=before-optimization
bench-save:
	cargo bench --workspace -- --save-baseline $(name)

## Compare two criterion baselines using critcmp
## Install: cargo install critcmp
## Example: make bench-compare base=before new=after
bench-compare:
	@command -v critcmp >/dev/null 2>&1 || { echo "critcmp not found. Install: cargo install critcmp"; exit 1; }
	critcmp $(base) $(new)

## End-to-end benchmarks with hyperfine
bench-e2e: perf-preflight
	@command -v hyperfine >/dev/null 2>&1 || { echo "hyperfine not found. Install: brew install hyperfine"; exit 1; }
	@bash scripts/bench.sh

## Fetch-specific end-to-end benchmark
bench-e2e-fetch: perf-preflight
	@command -v hyperfine >/dev/null 2>&1 || { echo "hyperfine not found. Install: brew install hyperfine"; exit 1; }
	@bash scripts/bench.sh fetch

## HTTP server load benchmark
bench-e2e-server: perf-preflight
	@command -v python3 >/dev/null 2>&1 || { echo "python3 not found"; exit 1; }
	@bash scripts/bench.sh http-server

## Streams-specific end-to-end benchmark
bench-e2e-streams: perf-preflight
	@command -v hyperfine >/dev/null 2>&1 || { echo "hyperfine not found. Install: brew install hyperfine"; exit 1; }
	@bash scripts/bench.sh streams

## dhat heap allocation profiling
## Example: make dhat file=./tests/web/fetch.js
dhat:
	cargo run --manifest-path ./cli/Cargo.toml --features dhat-heap -- run $(file)
	@echo "Output: dhat-heap.json — open at https://nnethercote.github.io/dh_view/dh_view.html"

## samply profiling (Firefox Profiler UI)
## Install: cargo install samply
## Example: make profile-samply file=./tests/web/fetch.js
profile-samply: release
	@command -v samply >/dev/null 2>&1 || { echo "samply not found. Install: cargo install samply"; exit 1; }
	samply record ./target/release/kedo run $(file)

## macOS Instruments — Time Profiler
## Example: make profile-instruments file=./tests/web/fetch.js
profile-instruments: release
	xcrun xctrace record --template "Time Profiler" --launch -- ./target/release/kedo run $(file)

## macOS Instruments — Allocations
## Example: make profile-allocations file=./tests/web/fetch.js
profile-allocations: release
	xcrun xctrace record --template "Allocations" --launch -- ./target/release/kedo run $(file)

## macOS Instruments — CPU Counters (PMC: cycles, instructions, cache misses, branch mispredictions)
## Example: make profile-counters file=./tests/web/fetch.js
profile-counters: release
	xcrun xctrace record --template "CPU Counters" --launch -- ./target/release/kedo run $(file)

## macOS Instruments — CPU Profiler (lightweight sampling profiler)
## Example: make profile-cpu file=./tests/web/fetch.js
profile-cpu: release
	xcrun xctrace record --template "CPU Profiler" --launch -- ./target/release/kedo run $(file)

## Linux perf — detailed CPU counters
## Example: make perf-stat file=./tests/web/fetch.js
perf-stat: release
	@command -v perf >/dev/null 2>&1 || { echo "perf not found. Install linux-tools/perf for this kernel"; exit 1; }
	perf stat -d ./target/release/kedo run $(file)

## Linux perf — branch counter summary
## Example: make perf-branch file=./tests/web/fetch.js
perf-branch: release
	@command -v perf >/dev/null 2>&1 || { echo "perf not found. Install linux-tools/perf for this kernel"; exit 1; }
	perf stat -e branches,branch-misses ./target/release/kedo run $(file)

## Linux perf — cache counter summary
## Example: make perf-cache file=./tests/web/fetch.js
perf-cache: release
	@command -v perf >/dev/null 2>&1 || { echo "perf not found. Install linux-tools/perf for this kernel"; exit 1; }
	perf stat -e cache-references,cache-misses,L1-dcache-loads,L1-dcache-load-misses ./target/release/kedo run $(file)

.PHONY: run build release lib lib-release test test-module build-lib bundle bundle-std wpt-smoke wpt-preflight security-smoke jsc-preflight build-rust-jsc-static check-types release-target-check audit-phase01 perf-preflight \
	bench bench-pkg bench-save bench-compare bench-e2e bench-e2e-fetch bench-e2e-server bench-e2e-streams dhat \
	profile-samply profile-instruments profile-allocations profile-counters profile-cpu \
	perf-stat perf-branch perf-cache
