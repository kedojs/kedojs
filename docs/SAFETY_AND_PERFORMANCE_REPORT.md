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

---

## 2. Memory Safety Audit — Red Flags

### 2.1 CRITICAL — `unsafe impl Send + Sync` on `TimerQueue` (timer_queue.rs:49-51)

```rust
unsafe impl<T> Send for TimerQueue<T> where T: Clone {}
unsafe impl<T> Sync for TimerQueue<T> where T: Clone {}
```

**Problem:** `TimerQueue` contains `RefCell<BTreeMap<...>>`, `RefCell<HashMap<...>>`, `RefCell<Option<Waker>>` and `Cell<usize>`. None of these are `Sync`. Declaring `Sync` means multiple threads could call `borrow_mut()` on the same `RefCell` simultaneously, causing **undefined behavior** (not a panic — the `RefCell` runtime check is only valid on a single thread).

**Why it exists:** `CoreState` wraps `TimerQueue` in `Arc<TimerQueue<T>>` and the state is stored as `JSContext` shared data, which seems to require `Send`. But JSC's context is single-threaded — the `Arc` is there for lifetime convenience, not cross-thread sharing.

**Risk level:** HIGH if any tokio spawn or future ever accesses TimerQueue from a worker thread. Currently safe only because the runtime is single-threaded. One wrong `tokio::spawn` (instead of `spawn_local`) and this becomes a data race → SEGV.

**Recommendation:** 
- Replace `Arc<TimerQueue>` with `Rc<TimerQueue>` — this statically prevents cross-thread use.
- If `Arc` is needed for `JSContext::set_shared_data`, wrap it in a `thread_local!` or add `Mutex` for the interior state.
- **Never** add `unsafe impl Sync` to a type containing `RefCell`.

### 2.2 HIGH — `unsafe Pin::new_unchecked` in `TimerQueue::poll_timers` (timer_queue.rs:241)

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

### 2.3 HIGH — `downcast_ref_mut` Mutable Aliasing (kedo_utils/utils.rs:121)

```rust
pub unsafe fn downcast_ref_mut<T: 'static>(this: &JSObject) -> Option<&mut T> {
    unsafe { this.get_private_data_mut::<T>() }
```

**Problem:** This creates a `&mut T` from a `&JSObject`. If the same JS object is referenced elsewhere (e.g., closures, GC roots), two `&mut T` references can exist simultaneously → undefined behavior per Rust's aliasing rules.

**Current safety:** Every call site is a synchronous JS callback where JS guarantees single-threaded exclusive access to the object during the callback. The `// SAFETY:` comments document this. **However**, there's no compile-time guarantee and one incorrect call in an async context would be silent UB.

**Recommendation:** 
- For synchronous callbacks: the current pattern is acceptable with SAFETY comments.
- For async work: the take/restore pattern (already implemented in `channel_op_read`, `op_read_decoded_stream`, `op_read_async_request_event`) is the correct approach. **Do not use `downcast_ref_mut` across await points.**
- Consider adding a debug-mode assertion (e.g., a borrow flag) to catch double-mutable-access at runtime.

### 2.4 MEDIUM — `ManuallyDrop` Wrappers (kedo_utils/utils.rs)

`ManuallyDropArc<T>`, `ManuallyDropClone<T>`, `ManuallyDropRc<T>` exist as wrappers around `ManuallyDrop`. These prevent drop from running, which means:
- If the inner value is never explicitly taken/dropped, it leaks.
- If `take()` is called twice, double-free → SEGV.

**Current safety:** `ManuallyDropClone` is used for state downcasting (now replaced with `&CoreState`). The remaining usages are `ManuallyDrop::new(bytes)` in `bytes_to_js_value` / `stream_codec.rs` where the bytes are handed to `JSTypedArray::with_bytes` which presumably takes ownership of the data.

**Recommendation:** Audit whether `JSTypedArray::with_bytes` actually takes ownership or copies. If it copies, the `ManuallyDrop` is a memory leak. If it takes ownership, document it. Consider using `JSTypedArray::from_bytes` if available (copies, no ManuallyDrop needed), and benchmark the difference.

### 2.5 MEDIUM — `take_private_data` / `set_private_data` Lifecycle

The async pattern of:
1. `take_private_data` (removes Rust data from JS object)
2. Do async work
3. `set_private_data` (restores data)

Is fundamentally sound but has these risks:
- If the async task panics between steps 1 and 3, the data is leaked (never restored, never dropped).
- If the JS object is GC'd between steps 1 and 3 (prevented by `protect()`/`unprotect()` — but if `protect()` is forgotten, SEGV).
- If `set_private_data` fails (returns `false`), the data is dropped but the JS object is left in a broken state.

**Current safety:** All call sites correctly protect/unprotect. The error paths do handle the failure case. This is sound.

**Recommendation:** No action needed. The comments and pattern are correct.

### 2.6 LOW — `op_send_event_response` Consumes Private Data (server.rs:425)

```rust
let http_sender = match unsafe { sender.take_private_data::<HttpResponseChannel>() } {
```

Takes ownership permanently — the sender JS object becomes a dead shell. This is intentional (oneshot response) but if JS code calls this twice, it gets a "Invalid resource object" error instead of a crash. Safe.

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

### 3.4 `bytes_to_js_value` — `ManuallyDrop` / Zero-Copy Question

```rust
fn bytes_to_js_value(ctx: &JSContext, bytes: Vec<u8>) -> JSResult<JSValue> {
    let mut bytes = ManuallyDrop::new(bytes);
    let chunk = JSTypedArray::with_bytes(ctx, bytes.as_mut_slice(), ...)?;
```

If `JSTypedArray::with_bytes` **copies** the data, then `ManuallyDrop` is a **memory leak** (original Vec is never freed). If it takes ownership via the pointer, it's correct.

**Impact:** Every stream chunk goes through this path. If it's copying + leaking, this is both a perf AND correctness bug.

**Action required:** Verify `with_bytes` semantics in rust-jsc. Add a unit test that checks for leaks.

### 3.5 `AsyncJobQueue` — `FuturesUnordered` Polling

```rust
futures: FuturesUnordered<FutureJobWrapper>,
```

`FuturesUnordered` polls ALL futures every time `poll_next` is called. With many concurrent async operations (e.g., 100 active fetch requests), this becomes O(n) polling per event loop tick.

**Impact:** LOW for typical workloads (<50 concurrent ops). MEDIUM-HIGH for server workloads with hundreds of concurrent connections.

**Alternative:** `tokio::task::JoinSet` or `tokio::task::LocalSet` with individual task spawning gives O(1) wake-up per ready future. But this requires careful integration with the native job queue (jobs must run on the JS thread).

**Recommendation:** Benchmark with 100+ concurrent requests. If polling becomes a bottleneck, switch to `tokio::task::LocalSet::spawn_local` for futures.

### 3.6 `CoreState::clone()` — Excessive Arc Cloning

```rust
impl Clone for CoreState {
    fn clone(&self) -> Self {
        CoreState {
            job_queue: self.job_queue.clone(),       // Arc::clone (atomic inc)
            module_loader: self.module_loader.clone(), // Rc::clone (inc)
            timer_queue: self.timer_queue.clone(),    // Arc::clone (atomic inc)
            class_manager: self.class_manager.clone(), // Arc::clone (atomic inc)
            proto_manager: self.proto_manager.clone(), // Arc::clone (atomic inc)
        }
    }
}
```

Called once at startup. Not a hot path. No concern.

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

**Coverage:** Job queue (enqueue, ordering, async, waker, prevent_exit), module loader (synthetic, FS, resolver). Good.

**Gap:** `ClassTable` has no unit tests (just exercised transitively). `ProtoTable` has no tests. `CoreState` has no tests.

**Action:** Add:
- `ClassTable` insert/get/remove/contains with mock types
- `ProtoTable` insert/get  
- `CoreState` construction, accessors

### 5.2 `kedo_std` (56 tests) ✓

**Coverage:** Comprehensive — channels (bounded/unbounded, sync/async, close, completion), HTTP (fetch, server, request/response, auth, redirects, compression, encoder/decoder), TCP. Excellent.

**Gap:** `TimerQueue` has zero tests. This is one of the most complex and unsafe components.

**Action:** Add:
- Timer add/fire/clear
- Interval repeat  
- `poll_timers` with mock waker
- Concurrent timer handling
- Edge cases: zero duration, clear before fire, clear during fire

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

**Gap:** `downcast_ref`, `downcast_ref_mut`, `drop_ptr`, `ManuallyDropClone`, `ManuallyDropArc` — all untested.

**Action:** Add:
- `downcast_ref` with correct/incorrect type
- `ManuallyDropClone` new/take/deref
- `drop_ptr` with valid/null pointer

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
- Drop cleanup (set_shared_data(()) on drop)

---

## 6. Decision Framework

Every code change must answer these questions before merging:

### 6.1 Memory Safety Checklist

- [ ] **No new `unsafe`** blocks without `// SAFETY:` comment documenting the invariant
- [ ] **No `downcast_ref_mut` across await points** — use take/restore instead
- [ ] **No `unsafe impl Send/Sync`** on types with `RefCell`/`Cell` interior
- [ ] **`ManuallyDrop` justified** — document what takes ownership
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
| `ManuallyDrop` for typed arrays | `JSTypedArray::with_bytes` may take ownership of the buffer (zero-copy) | Copy via `from_bytes` | Potential performance regression — needs benchmarking |
| Removed explicit finalizers | `rust-jsc` auto-finalizes via typed `build::<T>()` — manual finalizers were redundant | Keep manual finalizers | Duplicate cleanup, risk of double-free |
| `Ordering::Relaxed` for atomics | Single-threaded runtime, cross-thread ordering irrelevant | `Acquire/Release` | No performance difference on ARM, but `Relaxed` signals intent |

---

## Next Steps (Priority Order)

1. **[IMMEDIATE]** Verify `JSTypedArray::with_bytes` ownership semantics — this is either a leak or correct zero-copy. Check rust-jsc source.
2. **[HIGH]** Add `TimerQueue` unit tests — most complex unsafe component with zero coverage.
3. **[HIGH]** Set up `criterion` benchmarks for channels, class table, timer polling.
4. **[MEDIUM]** Add `kedo_web` integration tests for stream ops.
5. **[MEDIUM]** Consider replacing `TimerQueue`'s `unsafe impl Send+Sync` with `Rc` or proper synchronization.
6. **[LOW]** Add `kedo_utils` unit tests for downcast helpers.
7. **[LOW]** Replace `Pin::new_unchecked` in `TimerQueue` with `Box::pin`.
