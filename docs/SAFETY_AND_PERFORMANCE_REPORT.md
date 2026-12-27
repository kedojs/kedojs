# KedoJS Safety & Performance Analysis Report

**Date:** 2026-02-28  
**Scope:** All Rust crates in `packages/`, `cli/`, `kedo_js/`  
**Status:** 69/69 unit tests passing (`cargo test --lib -- --test-threads=1`)

---

## Table of Contents

1. [Unit Test Results](#1-unit-test-results)
2. [Memory Safety Audit — Red Flags](#2-memory-safety-audit--red-flags)
3. [Performance Red Flags](#3-performance-red-flags)
4. [Performance Measurement Plan](#4-performance-measurement-plan)
5. [Per-Module Correctness Strategy](#5-per-module-correctness-strategy)
6. [Decision Framework](#6-decision-framework)

---

## 1. Unit Test Results

```
kedo_core      11 passed
kedo_std       56 passed
kedo_web        2 passed
kedo_runtime    0 (integration only)
kedo_utils      0 (pure helpers)
kedo_macros     0 (compile-time)
bundler         0
Total:         69 passed, 0 failed
```

**Gaps:** `kedo_utils`, `kedo_macros`, `kedo_runtime`, `kedo_timers` have zero library-level tests. This is a correctness risk — see Section 5.

**2026-06-05 status:** The historical test count above is stale for the
current rust-jsc 1.0 migration branch. Linked runtime tests are currently
blocked in this environment until the rust-jsc static JavaScriptCore artifact
exists at `../rust-jsc/WebKit/WebKitBuild/RustJSC/JSCOnly/Release-Static/lib`
or a checked local `RUST_JSC_ARCHIVE` is provided. CoreGTK/system
JavaScriptCore is not KedoJS validation evidence.

**Panic-boundary update:** Console callbacks now use an infallible best-effort
formatter and contain no `unwrap` / `expect` release-path hits.
`SimpleJobQueue::enqueue_future_job` reports unsupported futures through a
native job error instead of panicking. `TimerQueue::poll_timers` no longer
unwraps internal map, sleep, or waker state, and timer callbacks avoid
argument-indexing panics for missing delay or clear arguments. `HttpRequest`
incoming body conversion no longer unwraps a taken stream, and unbounded
buffer-channel async writes return a fallible send result instead of reaching
`unreachable!`. The std bundler and std-builder binary now report SWC
load/resolve/parse/emit/output, scan, and bundle failures without panicking;
CLI/test-runner runtime creation and JS error formatting are fallible.
Stale commented panic-heavy URL/fs blocks were removed, and HTTP
decoder/encoder polling no longer uses clippy-denied single-iteration loops.
Console callbacks, timer globals, filesystem ops, runtime unhandled-rejection,
CLI test completion, web module utilities, signal ops, stream resources,
encoding/TextDecoder, fetch, HTTP request/server, and URL
callbacks/constructors now use rust-jsc's role-injected typed
callback/constructor signatures (`CallbackContext`, `ConstructorObject`,
typed object/function/numeric/rest arguments, and typed returns). Invalid or
exhausted signal resources now throw TypeError instead of silently returning.
The remaining P1.5 evidence gap is linked callback conversion/exception tests
in a JavaScriptCore environment; the broad text sweep now only finds helper,
module-loader ABI, and class `has_instance` cases rather than ordinary native
callback prefixes.
Remaining panic-boundary work is tracked in `docs/kedo-master-plan.md`.

---

## 2. Memory Safety Audit — Red Flags

### 2.1 RESOLVED IN WORKING TREE — `unsafe impl Send + Sync` on `TimerQueue`

The old implementation manually declared `TimerQueue<T>` as `Send` and `Sync`
even though it contained `RefCell` and `Cell` state.

**Problem:** `TimerQueue` contains `RefCell<BTreeMap<...>>`, `RefCell<HashMap<...>>`, `RefCell<Option<Waker>>` and `Cell<usize>`. None of these are `Sync`. Declaring `Sync` means multiple threads could call `borrow_mut()` on the same `RefCell` simultaneously, causing **undefined behavior** (not a panic — the `RefCell` runtime check is only valid on a single thread).

**Why it exists:** `CoreState` wraps `TimerQueue` in `Arc<TimerQueue<T>>` and the state is stored as `JSContext` shared data, which seems to require `Send`. But JSC's context is single-threaded — the `Arc` is there for lifetime convenience, not cross-thread sharing.

**Risk level:** HIGH if any tokio spawn or future ever accesses TimerQueue from a worker thread. Currently safe only because the runtime is single-threaded. One wrong `tokio::spawn` (instead of `spawn_local`) and this becomes a data race → SEGV.

**Recommendation:** 
- Replace `Arc<TimerQueue>` with `Rc<TimerQueue>` — this statically prevents cross-thread use.
- If `Arc` is needed for `JSContext::set_shared_data`, wrap it in a `thread_local!` or add `Mutex` for the interior state.
- **Never** add `unsafe impl Sync` to a type containing `RefCell`.

**2026-06-05 status:** Implemented for the Phase 0/1 migration pass.
`CoreState` now stores the timer queue in `Rc<TimerQueue<_>>`, and the unsafe
`Send` / `Sync` impls were removed from `packages/kedo_std/timer_queue.rs`.
Static validation still needs a local or released rust-jsc JavaScriptCore
archive for `rust_jsc_sys v1.0.0`.

### 2.2 RESOLVED IN WORKING TREE — `unsafe Pin::new_unchecked` in `TimerQueue::poll_timers`

```rust
let pin = unsafe {
    Pin::new_unchecked(&mut *self.sleep.sleep.borrow_mut().as_mut().unwrap())
        .poll(cx)
        .is_ready()
};
```

**Problem:** `Pin::new_unchecked` requires the caller to guarantee the value won't be moved after pinning. Here, the `Sleep` is inside a `RefCell<Option<Sleep>>` and gets replaced on line 121 (`*sleep = Some(sleep_until(...))`). If `poll_timers` is re-entered or the sleep is updated between polls, the pinning contract is violated → undefined behavior.

**Current safety:** In practice, the single-threaded event loop polls `poll_timers` sequentially, and the sleep is recreated fresh on each poll cycle (line 238–239). The `RefCell` prevents concurrent access on the same thread. So this is **currently safe but fragile**.

**Recommendation:** Store the `Sleep` as `Pin<Box<Sleep>>` or use `tokio::time::Sleep` behind a `Box::pin()` instead of `RefCell<Option<Sleep>>`. This eliminates the unsafe entirely.

**2026-06-05 status:** Implemented for the Phase 0/1 migration pass. The timer
queue now stores `Pin<Box<Sleep>>`, so the pinning invariant is encoded in the
field type instead of an unsafe block.

### 2.3 HIGH — `downcast_ref_mut` Mutable Aliasing (kedo_utils/utils.rs:121)

```rust
pub fn downcast_ref_mut<T: 'static>(
    this: &JSObject,
) -> Option<PrivateDataMut<'_, T>> {
    this.get_private_data_mut::<T>()
}
```

**Problem:** The old helper created a raw `&mut T` from a `&JSObject`. If the
same JS object was referenced elsewhere, two mutable references could exist at
the same time. The current guard-returning API reduces that aliasing risk, but
callers still need to keep mutable private-data borrows scoped to synchronous
callbacks.

**2026-06-05 status:** Improved in the Phase 0/1 migration pass. The helper now
returns rust-jsc's `PrivateDataMut` guard instead of a raw `&mut T`, so active
borrows are tracked by the shared private-data wrapper and take/drop/replace
operations refuse borrowed data. The wrapper is no longer an unsafe KedoJS API;
the remaining unsafe private-data restore operation is centralized in a private
`restore_private_data` helper inside `kedo_utils`. Call sites still need
per-resource lifecycle tests and typed wrappers where async ownership is
involved.

**Recommendation:** 
- For synchronous callbacks: the current guard-returning pattern is acceptable.
- For async work: the take/restore pattern (already implemented in `channel_op_read`, `op_read_decoded_stream`, `op_read_async_request_event`) is the correct approach. **Do not use `downcast_ref_mut` across await points.**
- Consider adding a debug-mode assertion (e.g., a borrow flag) to catch double-mutable-access at runtime.

### 2.4 RESOLVED IN WORKING TREE — `ManuallyDrop` Usage In Typed-Array Bridges

The unused `ManuallyDropArc<T>`, `ManuallyDropClone<T>`, and
`ManuallyDropRc<T>` wrappers were removed in the Phase 0/1 migration pass after
a workspace search showed they were only defined and re-exported. A follow-up
audit verified that rust-jsc's `JSTypedArray::with_bytes` copies by delegating
to `with_owned_bytes(bytes.to_vec(), ...)`, so KedoJS' old `ManuallyDrop`
bridges leaked the original vector and then copied the bytes again.

**2026-06-05 status:** Implemented for the Phase 0/1 migration pass.
`kedo_utils::uint8_array_from_bytes` now routes byte-to-`Uint8Array`
conversion through rust-jsc's safe `JSTypedArray::with_owned_bytes` transfer
API. Stream, decoded-stream, fetch request, and fetch response bridges use this
helper. Stream writes and TextDecoder paths now use safe `as_vec` copies rather
than temporary JavaScriptCore byte-pointer unsafe calls. A package/CLI sweep for
`ManuallyDrop`, `with_bytes_no_copy`, `bytes_from_value`, direct `.bytes()?`,
and `JSTypedArray::with_bytes` returns no release-path hits.

**Recommendation:** Add linked runtime tests for BYOB views, fetch bodies,
Buffer-style sources, file reads, and TextDecoder large-input behavior. Revisit
borrowed byte views only after a same-workload benchmark shows the copy is a
real bottleneck.

### 2.5 MEDIUM — `take_private_data` / `set_private_data` Lifecycle

The async pattern of:
1. `take_private_data` (removes Rust data from JS object)
2. Do async work
3. `set_private_data` (restores data)

Is fundamentally sound but has these risks:
- If the async task panics between steps 1 and 3, the data is leaked (never restored, never dropped).
- If the JS object is GC'd between steps 1 and 3 (now guarded with
  `ProtectedObject`, but each async resource path still needs tests).
- If `set_private_data` fails (`PrivateDataSetStatus::Unsupported` or
  `Borrowed`), the data is dropped but the JS object is left in a broken state.

**Current safety:** Reusable async read resources now use
`kedo_utils::InFlightPrivateData<T>`, which protects the JS object, owns the
taken resource while the async read is pending, restores explicitly before the
native callback observes the result, and attempts restore in `Drop` if the
future is cancelled before completion. Direct `set_private_data` restore calls
remain centralized in a private `restore_private_data` helper, which owns the
local safety comment and returns `PrivateDataSetStatus` for the guard to check.
Consume-only private data now uses `kedo_utils::OneShotPrivateData<T>`; the HTTP
response sender uses it because `HttpResponseChannel::send` consumes the channel and
intentionally leaves the JS sender object spent.

**Recommendation:** Keep the centralized helper/guard and add lifecycle tests
for cancellation, failed restore, wrong type, double read/send, and GC/drop
order before marking P1.4 complete.

### 2.6 LOW — `op_send_event_response` Consumes Private Data

```rust
let http_sender = OneShotPrivateData::<HttpResponseChannel>::take(sender)?;
```

Takes ownership permanently through the consume-only helper. The sender JS
object becomes a spent one-shot resource. This is intentional, and if JS code
calls this twice it gets an "Invalid resource object" error instead of a crash.
Linked lifecycle coverage for double-send and GC/drop order is still required
before P1.4 is complete.

### 2.7 LOW — `Ordering::Relaxed` on Channel Close Flags

```rust
self.closed.store(true, Ordering::Relaxed);
// ...
if self.closed.load(Ordering::Relaxed) { return Err(StreamError::Closed); }
```

**Problem:** `Relaxed` ordering provides no happens-before guarantee. On x86-64 (macOS), this is practically fine because x86 has strong memory ordering. On ARM (Apple Silicon), a store with `Relaxed` could technically be reordered after subsequent operations.

**Current safety:** Since the runtime is single-threaded (tokio current_thread), there's no real cross-thread visibility issue. The `Arc<AtomicBool>` is used for `Send` compatibility, not actual multi-threading.

**Recommendation:** If this ever becomes multi-threaded, upgrade to `Ordering::Release` (store) / `Ordering::Acquire` (load). For now, `Relaxed` is fine and has no performance cost on ARM anyway.

---

## 3. Performance Red Flags

### 3.1 `StreamCompletion` Uses `Rc<RefCell<...>>` — Memory Indirection

Every `StreamCompletion::close()` and `is_closed()` does:
- `Rc` deref → pointer chase (L1 cache miss likely)
- `RefCell::borrow_mut()` → runtime borrow check (compare + branch)
- Waker clone on every pending poll

For high-throughput streams, this is measurable overhead.

**Impact:** LOW-MEDIUM for typical HTTP workloads, MEDIUM for micro-benchmarks.

**Alternative:** Use a flat struct with the closed flag inline and the waker stored directly. No Rc/RefCell needed since this is single-threaded.

### 3.2 `ClassTable` Lookup — `FxHashMap<TypeId, JSClass>` ✓ 

Already optimized with `FxHashMap` + capacity preallocation. `TypeId` hashing via `FxHashMap` is essentially free (identity hash). This is optimal.

### 3.3 `TimerQueue` — BTreeMap for Timer Storage

```rust
timers: RefCell<BTreeMap<Instant, Vec<TimerData>>>
```

`BTreeMap` has O(log n) insertion and O(log n) lookup with poor cache locality (B-tree nodes are heap-allocated). For a timer queue:
- Typical use: <100 timers → BTreeMap is fine.
- Under load: timer-heavy workloads (e.g., HTTP connection timeouts) could see 1000+ timers.

**Alternative:** A min-heap (`BinaryHeap`) would have O(log n) insert, O(1) peek, O(log n) pop with better cache locality. `tokio::time::DelayQueue` is another option that handles deduplication.

**Recommendation:** Benchmark before changing. BTreeMap's ordered iteration is used in `poll_timers` (line 182: `take_while`), which is elegant but not perf-critical.

### 3.4 `bytes_to_js_value` — Owned `Uint8Array` Transfer

```rust
fn bytes_to_js_value(ctx: &JSContext, bytes: Vec<u8>) -> JSResult<JSValue> {
    let chunk = uint8_array_from_bytes(ctx, bytes)?.into();
```

The old `ManuallyDrop` bridge was both a memory leak and an extra copy because
`JSTypedArray::with_bytes` copies into owned backing storage. The current bridge
uses `JSTypedArray::with_owned_bytes`, so an already-owned `Vec<u8>` is
transferred to JavaScriptCore with a Rust deallocator and no hidden lifetime
transfer.

**Impact:** Stream chunks that already arrive as `Vec<u8>` avoid the extra copy
and no longer leak. `bytes::Bytes` inputs still copy once into a `Vec<u8>`
before transfer because JavaScriptCore needs owned mutable backing storage.

**Action required:** Add linked runtime coverage and benchmark the
TextDecoder/stream/fetch byte paths before introducing any unsafe borrowed
fast path.

### 3.5 `AsyncJobQueue` — `FuturesUnordered` Polling

```rust
futures: FuturesUnordered<FutureJobWrapper>,
```

`FuturesUnordered` polls ALL futures every time `poll_next` is called. With many concurrent async operations (e.g., 100 active fetch requests), this becomes O(n) polling per event loop tick.

**Impact:** LOW for typical workloads (<50 concurrent ops). MEDIUM-HIGH for server workloads with hundreds of concurrent connections.

**Alternative:** `tokio::task::JoinSet` or `tokio::task::LocalSet` with individual task spawning gives O(1) wake-up per ready future. But this requires careful integration with the native job queue (jobs must run on the JS thread).

**Recommendation:** Benchmark with 100+ concurrent requests. If polling becomes a bottleneck, switch to `tokio::task::LocalSet::spawn_local` for futures.

### 3.6 `CoreState::clone()` — JS-thread Rc Cloning

```rust
impl Clone for CoreState {
    fn clone(&self) -> Self {
        CoreState {
            job_queue: self.job_queue.clone(),       // Rc::clone
            module_loader: self.module_loader.clone(), // Rc::clone (inc)
            timer_queue: self.timer_queue.clone(),    // Rc::clone
            class_manager: self.class_manager.clone(), // Rc::clone
            proto_manager: self.proto_manager.clone(), // Rc::clone
        }
    }
}
```

Called once at startup. The Phase 0/1 migration moved `CoreState` to
JS-thread-local `Rc` ownership, so this no longer performs atomic reference
counting or implies cross-thread JavaScriptCore access. Not a hot path.

### 3.7 `poll_timers` — Callback `clone()` for Interval Timers

```rust
tasks.push(callback.clone()); // line 222
```

For interval timers, the callback `T` is cloned every time it fires. If `T` is a small struct (like `JsProctectedCallable`), this is cheap. If `T` contains allocations, this could add up.

**Recommendation:** Check size of `JsProctectedCallable`. If it's just a pointer wrapper, no issue.

---

## 4. Performance Measurement Plan

### 4.1 What to Measure

| Layer | Metric | Tool |
|-------|--------|------|
| **Macro** | End-to-end script execution time | `hyperfine` (already set up) |
| **Micro** | Individual Rust function latency | `criterion` benchmarks |
| **Memory** | Peak RSS, allocation count | `dhat` (Rust) or Instruments (macOS) |
| **CPU** | CPU profile, hot functions | `flamegraph` (already in Makefile) |
| **Cache** | L1/L2/LLC miss rates | `cachegrind` (valgrind) or `perf stat` (Linux) / Instruments (macOS) |

### 4.2 Setup: Criterion Micro-Benchmarks (Recommended)

Add to workspace `Cargo.toml`:
```toml
[workspace.dependencies]
criterion = { version = "0.5", features = ["html_reports"] }
```

Create `packages/kedo_std/benches/channel_bench.rs`:
```rust
use criterion::{criterion_group, criterion_main, Criterion};
use kedo_std::{BoundedBufferChannel, BufferChannel, BufferChannelWriter, BufferChannelReader};
use tokio::runtime::Runtime;

fn bench_bounded_channel_throughput(c: &mut Criterion) {
    let rt = Runtime::new().unwrap();
    c.bench_function("bounded_channel_write_read_1k", |b| {
        b.iter(|| {
            rt.block_on(async {
                let mut channel = BoundedBufferChannel::<Vec<u8>>::new(1024);
                let writer = channel.acquire_writer().unwrap();
                let mut reader = channel.acquire_reader().unwrap();
                for _ in 0..1000 {
                    writer.write(vec![0u8; 64]).await.unwrap();
                    reader.read().await.unwrap();
                }
            })
        })
    });
}

criterion_group!(benches, bench_bounded_channel_throughput);
criterion_main!(benches);
```

Add to `packages/kedo_std/Cargo.toml`:
```toml
[[bench]]
name = "channel_bench"
harness = false

[dev-dependencies]
criterion.workspace = true
```

### 4.3 Setup: dhat Heap Profiling

Add `dhat` as a dev-dependency to the CLI crate:
```toml
[dev-dependencies]
dhat = "0.3"
```

Create a test binary or use `#[cfg(feature = "dhat")]`:
```rust
#[cfg(feature = "dhat")]
#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;
```

This gives per-allocation tracking: count, size, allocation site. Run with:
```bash
cargo run --features dhat -- run ./tests/performance/benchmark.js
```

### 4.4 Setup: Cache Analysis (macOS)

On Apple Silicon, use Instruments:
```bash
# CPU Counters → L1/L2 cache misses
xcrun xctrace record --template 'Counters' --launch ./target/release/kedo run ./tests/performance/benchmark.js
```

Or use `cachegrind` via Homebrew's valgrind (x86 only via Rosetta):
```bash
valgrind --tool=cachegrind ./target/release/kedo run ./tests/performance/benchmark.js
```

### 4.5 Comparing Changes (A/B Benchmarking)

Use `critcmp` to compare criterion results across git commits:
```bash
cargo install critcmp
# Baseline
git checkout main
cargo bench -- --save-baseline main
# Change
git checkout feature-branch
cargo bench -- --save-baseline feature
# Compare
critcmp main feature
```

For end-to-end:
```bash
hyperfine --export-json baseline.json './target/release/kedo run ./tests/performance/benchmark.js'
# After changes:
hyperfine --export-json feature.json './target/release/kedo run ./tests/performance/benchmark.js'
```

### 4.6 Continuous Tracking

Create `scripts/bench.sh`:
```bash
#!/bin/bash
set -e
echo "=== KedoJS Performance Suite ==="
echo "Git commit: $(git rev-parse --short HEAD)"
echo "Date: $(date)"
echo ""

# Build release
make release 2>&1 | tail -1

# Micro benchmarks
echo "--- Criterion Benchmarks ---"
cargo bench --package kedo_std 2>&1 | grep -E 'time:|thrpt:'

# Macro benchmarks  
echo "--- End-to-End Benchmarks ---"
hyperfine --warmup=5 --min-runs=10 \
  './target/release/kedo run ./tests/performance/benchmark.js' \
  --export-json "bench-results/$(git rev-parse --short HEAD).json"
```

---

## 5. Per-Module Correctness Strategy

### 5.1 `kedo_core` (11 tests) ✓

**Coverage:** Job queue (enqueue, ordering, async, waker, prevent_exit), module loader (synthetic, FS, resolver). The module-loader fixture now type-checks explicit synthetic default and named exports through the rust-jsc typed loader path.

**Gap:** `ClassTable` has no unit tests (just exercised transitively). `ProtoTable` has no tests. `CoreState` has no tests.

**Action:** Add:
- `ClassTable` insert/get/remove/contains with mock types
- `ProtoTable` insert/get  
- `CoreState` construction, accessors

### 5.2 `kedo_std` (56 tests) ✓

**Coverage:** Comprehensive — channels (bounded/unbounded, sync/async, close, completion), HTTP (fetch, server, request/response, auth, redirects, compression, encoder/decoder), TCP. Excellent.

**Coverage:** `TimerQueue` now has focused unit tests for blocking clear,
nonblocking liveness, due timeout polling, and interval requeueing.
Focused request-body and buffer-channel unit-test filters also pass after the
latest panic-boundary cleanup.

**Gap:** JS-level timer lifecycle/ref/unref/shutdown tests still require linked
JavaScriptCore validation.

**Action:** Add integration coverage for:
- JS `setTimeout` / `clearTimeout`
- JS `setInterval` / `clearInterval`
- runtime shutdown behavior with blocking and nonblocking timers
- edge cases: zero duration, clear before fire, clear during fire

### 5.3 `kedo_web` (2 tests)

**Coverage:** Only `test_signal` and `test_utils_module`. Almost nothing.

**Gap:** No tests for:
- Stream resource (bounded/unbounded) read/write/close via the JS ops
- Fetch client lifecycle
- HTTP server request dispatch
- Text encoding/decoding
- URL parsing
- Response construction

**Action:** This is the highest-risk module. Priorities:
1. Stream ops: `channel_op_read`, `channel_op_write`, `channel_op_close` — unit tests via mock JS context
2. Codec: `op_read_decoded_stream` — verify take/restore lifecycle
3. Server: `op_read_async_request_event` — verify async state machine

**Approach:** Use the existing `Runtime` from `kedo_runtime` to construct a real JS context, register classes, and exercise the ops from Rust. This is an integration test but runs as `#[test]`.

### 5.4 `kedo_utils` (0 tests)

**Coverage:** Zero.

**Gap:** `downcast_ref` and `downcast_ref_mut` need direct unit coverage. The
dead raw-pointer `drop_ptr` helper and unused `ManuallyDropClone` /
`ManuallyDropArc` wrappers were removed from the working tree.

**Action:** Add:
- `downcast_ref` with correct/incorrect type
- `downcast_ref_mut` with correct/incorrect type and borrow-guard behavior

### 5.5 `kedo_timers` (0 tests)

**Coverage:** Zero. `timers.rs` provides `Timer::init_globals` which installs `setTimeout`/`setInterval`/`clearTimeout`/`clearInterval` on the global object.

**Action:** Test via integration: create a Runtime, evaluate JS with `setTimeout`, verify callback fires via the event loop.

### 5.6 `kedo_macros` (0 tests)

**Coverage:** Compile-time macro — tested implicitly by every `#[js_class]` usage. Acceptable. Add explicit compile-fail tests if the macro API becomes more complex.

### 5.7 `kedo_runtime` (0 tests)

**Coverage:** Has test helpers (`new_context_state_with`, `new_runtime`) but no actual `#[test]` functions. The `cli/std_loader.rs` tests exercise module loading via Runtime.

**Action:** Add:
- `Runtime::new()` smoke test (no panic)
- `evaluate_script` basic expression
- `evaluate_module_from_source` with import
- `garbage_collect` doesn't crash
- Drop cleanup through `JSGlobalContext` shared-data cleanup

---

## 6. Decision Framework

Every code change must answer these questions before merging:

### 6.1 Memory Safety Checklist

- [ ] **No new `unsafe`** blocks without `// SAFETY:` comment documenting the invariant
- [ ] **No `downcast_ref_mut` across await points** — use take/restore instead
- [x] **No `unsafe impl Send/Sync`** on `TimerQueue` with `RefCell`/`Cell` interior
- [x] **Dead raw-pointer drop helpers removed** — no `drop_ptr` / `drop_raw`
  helper remains in `kedo_utils`
- [ ] **`protect()`/`unprotect()`** balanced on every code path (including error paths)

### 6.2 Performance Checklist

- [ ] **No heap allocation in hot path** unless benchmarked
- [ ] **No `clone()` where borrow suffices** — especially `String::clone()` and `Vec::clone()`
- [ ] **Benchmark before/after** for any change touching streams, channels, or event loop
- [ ] **Profile release build** — debug builds are 10-100x slower and mislead optimization

### 6.3 Correctness Checklist

- [ ] **Unit test** for any new public function
- [ ] **JS integration test** for any new op exposed to JS
- [ ] **Error path tested** — not just happy path
- [ ] **`cargo test --lib`** passes before merge

### 6.4 Why Each Prior Decision Was Made

| Decision | Why | Alternative Considered | Why Not |
|----------|-----|----------------------|---------|
| `FxHashMap` for ClassTable | TypeId is u128, fx-hash is identity-like for uniform keys. O(1) amortized lookup. | BTreeMap | O(log n) with worse cache locality for <100 entries |
| `Arc<AtomicBool>` for channel close | Needs to be `Send` for tokio channel writer. `Rc<Cell<bool>>` is not `Send`. | `Rc<Cell<bool>>` | Breaks `Send` bound on async futures |
| Take/restore pattern for async ops | `&mut T` across await is UB if JS object is accessed concurrently | Keep `downcast_ref_mut` | Cannot hold `&mut` across await — Rust prevents it, and it's UB |
| Owned byte transfer for typed arrays | KedoJS now uses `uint8_array_from_bytes` over rust-jsc's owned typed-array API, avoiding temporary pointer ownership in KedoJS. | Borrowed/no-copy views | Reintroduce only with linked lifecycle tests and benchmarks for hot paths. |
| Removed explicit finalizers | `rust-jsc` auto-finalizes via typed `build::<T>()` — manual finalizers were redundant | Keep manual finalizers | Duplicate cleanup, risk of double-free |
| `Ordering::Relaxed` for atomics | Single-threaded runtime, cross-thread ordering irrelevant | `Acquire/Release` | No performance difference on ARM, but `Relaxed` signals intent |

---

## Next Steps (Priority Order)

1. **[IMMEDIATE]** Add linked runtime coverage for BYOB views, fetch body bytes, file reads, and TextDecoder large-input behavior.
2. **[HIGH]** Add JS-level timer lifecycle/ref/unref/shutdown tests once JavaScriptCore linked validation is available.
3. **[HIGH]** Set up `criterion` benchmarks for channels, class table, timer polling.
4. **[MEDIUM]** Add `kedo_web` integration tests for stream ops.
5. **[MEDIUM]** Continue removing or documenting remaining release-path HTTP/file/URL/header panic sites.
6. **[LOW]** Add `kedo_utils` unit tests for downcast helpers.
7. **[LOW]** Add regression coverage for `Pin<Box<Sleep>>` timer polling behavior.
