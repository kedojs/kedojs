# Runtime Architecture Contracts

Status date: 2026-06-05

This note records the current Phase 1 KedoJS runtime contracts for ownership,
thread affinity, exceptions, and async completions. It is intentionally narrower
than the master plan: it names the owning Rust types and the rules future
changes must preserve.

## Context And State Ownership

`kedo_runtime::Runtime` owns the JavaScriptCore global context:

- owner: `packages/kedo_runtime/src/runtime.rs`
- type: `rust_jsc::JSGlobalContext`
- access pattern: borrow `&JSContext` from `Runtime` on the JavaScript thread
- shutdown rule: the global context is released by `Runtime` drop; active
  protected handles, inspector sessions, and callbacks must not outlive it

Runtime state is installed with `JSContext::set_shared_data` during
`Runtime::new()`. The returned `PrivateDataSetStatus` is checked, and runtime
construction fails with a JavaScript error if state installation fails.

`kedo_core::CoreState` is JS-thread-local state:

- `Rc<RefCell<AsyncJobQueue>>`
- `Rc<RefCell<CoreModuleLoader>>`
- `Rc<TimerQueue<JsProctectedCallable>>`
- `Rc<ClassTable>`
- `Rc<ProtoTable>`

Those `Rc` fields are not an optimization detail. They encode that KedoJS state
is not cross-thread JavaScriptCore state. Do not replace them with `Arc` unless a
new type-level handoff contract proves that no JavaScriptCore handle is touched
off the JavaScript thread.

Use `kedo_core::try_state(&ctx)` for shared-state access. Missing state is a
JavaScript `TypeError`, not a panic.

## JavaScript Thread Affinity

JavaScriptCore handles are thread-affine in KedoJS. This includes `JSContext`,
`JSGlobalContext`, `JSObject`, `JSValue`, protected handles, class/prototype
objects, private-data resources, inspector sessions, and module-loader callback
state.

Allowed cross-thread data is plain Rust data that does not contain a
JavaScriptCore handle. Network and filesystem workers may move paths, byte
buffers, request metadata, response metadata, and channels, then schedule a
native job back onto the runtime event loop before touching JavaScript.

`TimerQueue` remains `RefCell`/`Cell` based and is intentionally not `Send` or
`Sync`. Timer callbacks are protected JavaScript callables that are polled and
called from the runtime event loop.

## Native Callbacks And Exceptions

Native callbacks and constructors should use rust-jsc typed callback signatures:

- `CallbackContext`
- `ConstructorObject`
- typed `JSObject`, `JSFunction`, numeric, optional, and `Rest<T>` arguments
- `JSResult<T>` or typed returns through rust-jsc conversion traits

Normal runtime failure paths must return `JSError` or a typed `Result` that is
converted into a JavaScript exception or promise rejection. Do not use
`unwrap`, `expect`, `panic!`, `todo!`, or `unreachable!` in callback, host-op,
module-loader, timer/job, async-completion, or finalizer paths.

Best-effort diagnostic formatting must tolerate failed JavaScript string
conversion. If stringification fails, use a fallback string and continue
reporting the original error.

## Jobs And Async Completions

KedoJS async completions return to JavaScript through `kedo_core::AsyncJobQueue`:

- async work returns a `NativeJob`
- `NativeJob` receives `&JSContext` when it runs
- queued jobs run from `Runtime::run_event_loop`
- job errors return `JSError` through `JobQueue::run_jobs` and
  `Runtime::idle()`
- job errors are not allowed to panic across JavaScriptCore or be swallowed
- blocking future jobs keep the runtime alive until they resolve
- nonblocking future jobs do not keep the runtime alive

The queue's futures are polled by the runtime event loop. `Runtime::run_event_loop`
polls pending queue futures, runs ready native jobs on the JavaScript thread,
then checks final idle state after ready jobs drain. The queue stores the last
runtime waker that polled it; enqueueing either a blocking or nonblocking future
wakes that task when it exists.

Timer callback failures and native job failures complete `Runtime::idle()` with
the original `JSError`. CLI and test-runner callers must report that error as a
runtime failure instead of continuing with a partially handled event loop.

Nonblocking futures are progress-only work: they may complete while the runtime
is already alive for another reason, but they must not extend runtime liveness
by themselves. If a lower-level Rust component uses `tokio::spawn`, that spawned
task must not capture or touch JavaScriptCore handles. It must communicate back
through owned Rust data, channels, or a runtime job that executes on the
JavaScript thread.

Async work that needs to call JavaScript must protect the callback or object
before queuing the work, then use the protected handle only from the native job
that runs on the JavaScript thread.

## Protected Handles

Use rust-jsc RAII handles for JavaScript values that must survive across
turns:

- `ProtectedObject`
- `ProtectedValue`

KedoJS release paths should not call manual `protect()` or `unprotect()`. A
protected handle must have an owner whose drop path is obvious from the type
that stores it.

## Private Data Resources

For synchronous callback access, use guarded private-data borrows:

- `kedo_utils::downcast_ref`
- `kedo_utils::downcast_ref_mut`

Do not hold those guards across an await point or store them in queued work.

For reusable async resources that are temporarily moved out of a JavaScript
object, use `kedo_utils::InFlightPrivateData<T>`. It protects the owning object,
owns the removed resource while work is pending, restores explicitly on success,
and attempts restore in `Drop` if the future is cancelled before completion.
Taking a resource returns `Result<_, PrivateDataTakeError>`, preserving empty,
wrong-type, and borrowed-slot failures for JavaScript resource errors. Explicit
restore returns `Result<(), PrivateDataRestoreError>`; native jobs must convert
restore errors into JavaScript resource failures before invoking callbacks with
success values.

For consume-only resources, use `kedo_utils::OneShotPrivateData<T>`. A one-shot
resource intentionally leaves the JavaScript object spent after successful use.
Double-use must become a `PrivateDataTakeError`-backed JavaScript resource
error, not a Rust panic.

The only direct `set_private_data` restore operation in KedoJS should remain
centralized in the private `restore_private_data` helper inside `kedo_utils`,
with the local safety comment. Release paths should use
`InFlightPrivateData::restore()` so the restore result is a must-handle
`Result`.

## Typed Arrays And Byte Ownership

Byte-to-JavaScript handoff uses explicit ownership:

- `kedo_utils::uint8_array_from_bytes` transfers an owned `Vec<u8>` into a
  JavaScriptCore-owned `Uint8Array`
- typed-array and ArrayBuffer reads use copied `as_vec` paths in current KedoJS
  code

Do not introduce borrowed or no-copy views unless the API is marked unsafe or
the lifetime is encoded in a wrapper, and only after a same-workload benchmark
shows the copy is a real bottleneck.

## Module Loader

KedoJS module policy lives in KedoJS, not WebKit. `CoreModuleLoader` owns
runtime-specific resolution and source policy over the public rust-jsc module
loader APIs.

Module errors must include the module id and, where available, referrer context.
Errors should become JavaScript exceptions or promise rejections through the
module API, not panics or silent fallbacks.

## Validation Gaps

This architecture contract is not full validation. Remaining linked-runtime
evidence is required for:

- missing or mismatched shared state in callbacks,
- protected-handle drop and cancellation paths,
- private-data wrong type, failed restore, double-use, and GC/drop ordering,
- promise resolver lifetime and unhandled-rejection behavior,
- typed-array BYOB, fetch body, file read, and TextEncoder/TextDecoder behavior,
- timer/job shutdown and ref/unref behavior,
- module loader referrer-context and async module failures.

Release validation requires the rust-jsc static JavaScriptCore artifact or a
checked local `RUST_JSC_ARCHIVE`. CoreGTK/system JavaScriptCore is unsupported
for KedoJS because it does not expose the fork APIs this runtime uses.

## Change Checklist

When adding runtime, std, web, or CLI code that touches JavaScriptCore:

- keep JavaScriptCore handles on the JavaScript thread,
- return `JSResult` or typed errors for normal failures,
- protect JavaScript values that cross event-loop turns,
- use private-data guards instead of raw take/restore patterns,
- document ownership and cancellation behavior for new async resources,
- add linked lifecycle tests before promoting the behavior to stable.
