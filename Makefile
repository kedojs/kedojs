# Run: make [target] [file=filename]
# How to run test for a module: make test-module module=text_encoding::tests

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
bench-e2e:
	@command -v hyperfine >/dev/null 2>&1 || { echo "hyperfine not found. Install: brew install hyperfine"; exit 1; }
	@bash scripts/bench.sh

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

.PHONY: run build release lib lib-release test test-module build-lib bundle bundle-std \
	bench bench-pkg bench-save bench-compare bench-e2e dhat \
	profile-samply profile-instruments profile-allocations profile-counters profile-cpu
