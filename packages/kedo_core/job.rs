use std::{
    cell::RefCell,
    collections::VecDeque,
    fmt::Debug,
    future::Future,
    pin::Pin,
    rc::{Rc, Weak},
    task::{Context, Poll, Waker},
};

use futures::{stream::FuturesUnordered, StreamExt as _};
use rust_jsc::JSError;

/// Result type used by native jobs that run on the JavaScript thread.
pub type JsResult<T> = Result<T, JSError>;

type NativeJobFn = dyn FnOnce(&rust_jsc::JSContext) -> JsResult<()>;

/// Builds a `NativeJob`, attaching a debug tag in debug builds.
///
/// The closure runs later on the JavaScript thread and receives the active
/// `JSContext`. It must return errors as `JSError` values instead of panicking
/// across JavaScriptCore.
#[macro_export]
macro_rules! native_job {
    ($tag:expr, $closure:expr) => {{
        let job = kedo_core::NativeJob::new($closure);
        #[cfg(debug_assertions)]
        let job = job.set_tag($tag);
        job
    }};
}

/// A one-shot completion that mutates JavaScript-visible state.
///
/// `NativeJob` is intentionally not `Send`: it stores a closure that receives a
/// borrowed `rust_jsc::JSContext` and must be executed by the runtime event loop
/// on the JavaScript thread.
pub struct NativeJob {
    f: Box<NativeJobFn>,
    // add attribute to job name for debugging only
    #[cfg(debug_assertions)]
    tag: String,
}

impl Debug for NativeJob {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut debug_struct = f.debug_struct("NativeJob");
        debug_struct.field("f", &"Closure");
        #[cfg(debug_assertions)]
        debug_struct.field("tag", &self.tag);
        debug_struct.finish()
    }
}

impl NativeJob {
    /// Creates a new native job from a JS-thread closure.
    ///
    /// # Errors
    ///
    /// The closure should return a `JSError` for JavaScript-visible failures.
    /// Job execution code must not panic across JavaScriptCore callbacks.
    pub fn new<F>(f: F) -> Self
    where
        F: FnOnce(&rust_jsc::JSContext) -> JsResult<()> + 'static,
    {
        Self {
            f: Box::new(f),
            #[cfg(debug_assertions)]
            tag: "Unnamed".to_string(),
        }
    }

    #[cfg(debug_assertions)]
    /// Assigns a debug-only tag to this job.
    pub fn set_tag(mut self, name: &str) -> Self {
        self.tag = name.to_string();
        self
    }

    /// Calls the native job with the active JavaScriptCore context.
    ///
    /// # Errors
    ///
    /// Returns the `JSError` produced by the job closure. Callers should report
    /// or propagate the error without panicking.
    pub fn call(self, context: &rust_jsc::JSContext) -> JsResult<()> {
        (self.f)(context)
    }
}

/// A future that resolves into a JavaScript-thread native job.
///
/// The future may perform async Rust work, but it must not touch JavaScriptCore
/// handles while it is polled.
pub type FutureJob = Pin<Box<dyn Future<Output = NativeJob> + 'static>>;

/// A queue of `ECMAscript` [Jobs].
///
/// This is the main API that allows creating custom event loops with custom job queues.
///
/// [Jobs]: https://tc39.es/ecma262/#sec-jobs
pub trait JobQueue {
    /// [`HostEnqueuePromiseJob ( job, realm )`][spec].
    ///
    /// Enqueues a [`NativeJob`] on the job queue.
    ///
    /// # Requirements
    ///
    /// Per the [spec]:
    /// > An implementation of `HostEnqueuePromiseJob` must conform to the
    /// > requirements in [9.5][Jobs] as well as the following:
    /// > - If `realm` is not null, each time `job` is invoked the
    /// >   implementation must perform implementation-defined steps such that
    /// >   execution is prepared to evaluate ECMAScript code at the time of
    /// >   job's invocation.
    /// > - Let `scriptOrModule` be `GetActiveScriptOrModule()` at the time
    /// >   `HostEnqueuePromiseJob` is invoked. If realm is not null, each time
    /// >   job is invoked the implementation must perform implementation-defined
    /// >   steps such that `scriptOrModule` is the active script or module at
    /// >   the time of job's invocation.
    /// > - Jobs must run in the same order as the `HostEnqueuePromiseJob` invocations that scheduled them.
    ///
    /// the implementer must only guarantee that jobs are run in the same order as they're enqueued.
    ///
    /// [spec]: https://tc39.es/ecma262/#sec-hostenqueuepromisejob
    /// [Jobs]: https://tc39.es/ecma262/#sec-jobs
    fn enqueue_promise_job(&self, job: NativeJob);

    /// Runs all jobs in the queue.
    ///
    /// Running a job could enqueue more jobs in the queue. The implementor of the trait
    /// determines if the method should loop until there are no more queued jobs or if
    /// it should only run one iteration of the queue.
    ///
    /// # Errors
    ///
    /// Returns the first `JSError` produced by a queued native job. Callers
    /// must surface that error as an event-loop failure, uncaught exception, or
    /// promise rejection instead of continuing silently.
    fn run_jobs(&self, context: &rust_jsc::JSContext) -> JsResult<()>;

    /// Enqueues a new [`Future`] job on the job queue.
    ///
    /// On completion, `future` returns a new [`NativeJob`] that needs to be enqueued into the
    /// job queue to update the state of the inner `Promise`, which is what ECMAScript sees. Failing
    /// to do this will leave the inner `Promise` in the `pending` state, which won't call any `then`
    /// or `catch` handlers, even if `future` was already completed.
    fn enqueue_future_job(&self, future: FutureJob);

    /// Returns the number of queued native jobs.
    fn len(&self) -> usize;

    /// Returns whether the queue has no queued native jobs.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A simple FIFO job queue that bails on the first error.
///
/// This is the default job queue for the [`Context`], but it is mostly pretty limited for
/// custom event queues.
///
/// KedoJS currently uses `AsyncJobQueue` for runtime integration.
#[derive(Default)]
pub struct SimpleJobQueue {
    jobs: RefCell<VecDeque<NativeJob>>,
}

impl Debug for SimpleJobQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("SimpleQueue").field(&"..").finish()
    }
}

impl SimpleJobQueue {
    #[allow(dead_code)]
    /// Creates an empty synchronous FIFO job queue.
    pub fn new() -> Self {
        Self::default()
    }
}

impl JobQueue for SimpleJobQueue {
    fn enqueue_promise_job(&self, job: NativeJob) {
        self.jobs.borrow_mut().push_back(job);
    }

    fn run_jobs(&self, context: &rust_jsc::JSContext) -> JsResult<()> {
        // Yeah, I have no idea why Rust extends the lifetime of a `RefCell` that should be immediately
        // dropped after calling `pop_front`.
        let mut next_job = self.jobs.borrow_mut().pop_front();
        while let Some(job) = next_job {
            job.call(context)?;
            next_job = self.jobs.borrow_mut().pop_front();
        }
        Ok(())
    }

    fn enqueue_future_job(&self, _future: FutureJob) {
        self.enqueue_promise_job(NativeJob::new(|context| {
            Err(JSError::with_message(
                context,
                "future jobs are not supported in the simple job queue",
            )?)
        }));
    }

    fn len(&self) -> usize {
        self.jobs.borrow().len()
    }
}

/// Runtime-owned wrapper for a pending async completion.
///
/// Blocking wrappers keep the event loop alive until the future resolves. The
/// wrapper owns only Rust futures and queue bookkeeping; JavaScriptCore handles
/// must be protected separately and used only by the returned `NativeJob`.
pub struct FutureJobWrapper {
    future: FutureJob,
    // If true, the future prevents the event loop from exiting
    prevent_exit: bool,
    queue: Weak<RefCell<AsyncJobQueueInner>>,
}

impl Future for FutureJobWrapper {
    type Output = NativeJob;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let future = Pin::new(&mut self.future);
        let poll_result = future.poll(cx);
        if poll_result.is_ready() && self.prevent_exit {
            if let Some(queue) = self.queue.upgrade() {
                queue.borrow_mut().futures_prevent_exit_count -= 1;
            }
        }
        poll_result
    }
}

/// Shared inner state for the async job queue.
///
/// This state is held through `Rc<RefCell<_>>`, so it is local to the
/// JavaScript thread and not safe to share across worker threads.
pub struct AsyncJobQueueInner {
    /// Native jobs ready to run on the JavaScript thread.
    pub jobs: VecDeque<NativeJob>,
    /// Count of pending futures that keep the runtime alive.
    pub futures_prevent_exit_count: usize,
}

impl AsyncJobQueueInner {
    /// Appends a ready native job.
    pub fn push_job(&mut self, job: NativeJob) {
        self.jobs.push_back(job);
    }
}

/// Async completion queue used by the KedoJS runtime event loop.
///
/// Futures are polled by `Runtime::idle`/`Runtime::run_event_loop`. Completed
/// futures produce `NativeJob`s, and those jobs are executed with the runtime
/// `JSContext` on the JavaScript thread.
pub struct AsyncJobQueue {
    inner: Rc<RefCell<AsyncJobQueueInner>>,
    futures: FuturesUnordered<FutureJobWrapper>,
    waker: RefCell<Option<Waker>>,
}

impl Debug for AsyncJobQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("AsyncQueue").field(&"..").finish()
    }
}

impl AsyncJobQueue {
    /// Creates an empty async job queue.
    pub fn new() -> Self {
        Self {
            inner: Rc::new(RefCell::new(AsyncJobQueueInner {
                jobs: VecDeque::new(),
                futures_prevent_exit_count: 0,
            })),
            futures: FuturesUnordered::new(),
            waker: RefCell::new(None),
        }
    }

    /// Returns whether the queue has no ready jobs and no blocking futures.
    pub fn is_empty(&self) -> bool {
        let inner = self.inner.borrow();
        inner.jobs.is_empty() && inner.futures_prevent_exit_count == 0
    }

    /// Returns a weak handle to the inner queue state.
    ///
    /// This is used only for event-loop liveness bookkeeping. It does not grant
    /// permission to move JavaScriptCore handles across threads.
    pub fn leak(&self) -> Weak<RefCell<AsyncJobQueueInner>> {
        Rc::downgrade(&self.inner)
    }

    /// Polls pending futures and queues completed native jobs.
    ///
    /// Returns `Ready` when no ready jobs and no blocking futures remain.
    pub fn poll(&mut self, cx: &mut Context<'_>) -> Poll<()> {
        *self.waker.borrow_mut() = Some(cx.waker().clone());
        while let Poll::Ready(Some(job)) = self.futures.poll_next_unpin(cx) {
            self.enqueue_promise_job(job);
        }

        if self.is_empty() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    }

    /// Wakes the runtime task that last polled this queue, if any.
    pub fn wake(&self) {
        if let Some(waker) = self.waker.borrow().as_ref() {
            waker.wake_by_ref();
        }
    }

    /// Spawns a future that does not keep the runtime alive.
    ///
    /// The future must not touch JavaScriptCore while it is polled. It should
    /// return a `NativeJob` for JavaScript-visible completion.
    pub fn spawn_non_blocking(&self, future: FutureJob) {
        let wrapper = FutureJobWrapper {
            future,
            prevent_exit: false,
            queue: Weak::new(),
        };
        self.futures.push(wrapper);
        self.wake();
    }

    /// Spawns a future that keeps the runtime alive until completion.
    ///
    /// The future must not touch JavaScriptCore while it is polled. It should
    /// return a `NativeJob` for JavaScript-visible completion.
    pub fn spawn(&self, future: FutureJob) {
        let wrapper = FutureJobWrapper {
            future,
            prevent_exit: true,
            queue: Rc::downgrade(&self.inner),
        };
        self.inner.borrow_mut().futures_prevent_exit_count += 1;
        self.futures.push(wrapper);
        self.wake();
    }
}

impl Default for AsyncJobQueue {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(debug_assertions)]
fn log_job_error(error: &JSError, tag: &str) {
    let message = error
        .message()
        .map(|message| message.to_string())
        .unwrap_or_else(|_| "<message unavailable>".to_string());
    let stack = error
        .stack()
        .map(|stack| stack.to_string())
        .unwrap_or_else(|_| "<stack unavailable>".to_string());
    println!("Job: {:?}, Error: {:?}", tag, message);
    println!("Stack: {:?}", stack);
}

impl JobQueue for AsyncJobQueue {
    fn enqueue_promise_job(&self, job: NativeJob) {
        self.inner.borrow_mut().jobs.push_back(job);
    }

    fn run_jobs(&self, context: &rust_jsc::JSContext) -> JsResult<()> {
        let mut next_job = self.inner.borrow_mut().jobs.pop_front();
        while let Some(job) = next_job {
            #[cfg(debug_assertions)]
            let tag = job.tag.clone();

            if let Err(error) = job.call(context) {
                #[cfg(debug_assertions)]
                log_job_error(&error, &tag);
                return Err(error);
            };
            next_job = self.inner.borrow_mut().jobs.pop_front();
        }
        Ok(())
    }

    fn enqueue_future_job(&self, future: FutureJob) {
        self.spawn(future);
    }

    fn len(&self) -> usize {
        self.inner.borrow().jobs.len()
    }

    fn is_empty(&self) -> bool {
        AsyncJobQueue::is_empty(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::future::Future;
    use std::pin::Pin;
    use std::rc::{Rc, Weak};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    use std::task::{Context, Poll, Waker};

    // Helper function to create a no-op waker
    fn noop_waker() -> Waker {
        futures::task::noop_waker()
    }

    #[derive(Default)]
    struct CountingWake {
        wakes: AtomicUsize,
    }

    impl futures::task::ArcWake for CountingWake {
        fn wake_by_ref(arc_self: &Arc<Self>) {
            arc_self.wakes.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn test_enqueue_promise_job() {
        // Test that a NativeJob can be enqueued and executed
        let context = rust_jsc::JSContext::new();
        let queue = AsyncJobQueue::new();
        let executed = Rc::new(RefCell::new(false));

        let job = NativeJob::new({
            let executed = executed.clone();
            move |_ctx| {
                *executed.borrow_mut() = true;
                Ok(())
            }
        });

        queue.enqueue_promise_job(job);
        queue.run_jobs(&context).unwrap();

        assert!(*executed.borrow());
    }

    #[test]
    fn test_enqueue_future_job() {
        // Test that a FutureJob can be enqueued and executed
        let context = rust_jsc::JSContext::new();
        let mut queue = AsyncJobQueue::new();
        let executed = Rc::new(RefCell::new(false));

        let executed_clone = executed.clone();
        let future_job: FutureJob = Box::pin(async {
            NativeJob::new({
                move |_ctx| {
                    *executed_clone.borrow_mut() = true;
                    Ok(())
                }
            })
        });

        queue.enqueue_future_job(future_job);

        // Poll the queue to progress the future
        let waker = noop_waker();
        let mut cx = Context::from_waker(&waker);
        while queue.poll(&mut cx).is_pending() {
            queue.run_jobs(&context).unwrap();
        }

        assert!(*executed.borrow());
    }

    #[test]
    fn test_multiple_jobs_execution_order() {
        // Test that jobs are executed in the order they are enqueued
        let context = rust_jsc::JSContext::new();
        let queue = AsyncJobQueue::new();
        let execution_order = Rc::new(RefCell::new(vec![]));

        for i in 0..5 {
            let order = execution_order.clone();
            let job = NativeJob::new(move |_ctx| {
                order.borrow_mut().push(i);
                Ok(())
            });
            queue.enqueue_promise_job(job);
        }

        queue.run_jobs(&context).unwrap();

        assert_eq!(*execution_order.borrow(), vec![0, 1, 2, 3, 4]);
    }

    #[test]
    fn test_future_job_wrapper_poll() {
        // Test that FutureJobWrapper correctly polls the inner future
        let polled = Rc::new(RefCell::new(false));

        let future = TestFuture {
            polled: polled.clone(),
        };

        let mut wrapper = FutureJobWrapper {
            future: Box::pin(future),
            prevent_exit: false,
            queue: Weak::new(),
        };

        let waker = noop_waker();
        let mut cx = Context::from_waker(&waker);

        let poll_result = wrapper.future.as_mut().poll(&mut cx);

        assert!(*polled.borrow());
        assert!(poll_result.is_ready());
    }

    struct TestFuture {
        polled: Rc<RefCell<bool>>,
    }

    impl Future for TestFuture {
        type Output = NativeJob;

        fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
            *self.polled.borrow_mut() = true;
            Poll::Ready(NativeJob::new(|_ctx| Ok(())))
        }
    }

    #[test]
    fn test_async_job_queue_waker() {
        // Test that the waker is stored and can wake the executor
        let mut queue = AsyncJobQueue::new();

        // Initially, waker should be None
        assert!(queue.waker.borrow().is_none());

        // Create a waker and poll the queue
        let waker = noop_waker();
        let mut cx = Context::from_waker(&waker);
        let _ = queue.poll(&mut cx);

        // Waker should now be set
        assert!(queue.waker.borrow().is_some());
    }

    #[test]
    fn test_is_empty() {
        // Test that is_empty reflects the correct state
        let queue = AsyncJobQueue::new();

        assert!(queue.is_empty());

        queue.enqueue_promise_job(NativeJob::new(|_ctx| Ok(())));

        assert!(!queue.is_empty());
    }

    #[test]
    fn test_prevent_exit() {
        // Test that futures with prevent_exit set keep the queue from being empty
        let mut queue = AsyncJobQueue::new();
        let context = rust_jsc::JSContext::new();

        // Enqueue a future job that prevents exit
        let future_job: FutureJob = Box::pin(async { NativeJob::new(|_ctx| Ok(())) });
        queue.enqueue_future_job(future_job);

        assert!(!queue.is_empty());

        // Poll the queue to progress the future
        let waker = noop_waker();
        let mut cx = Context::from_waker(&waker);
        let _ = queue.poll(&mut cx);

        assert!(!queue.is_empty());
        queue.run_jobs(&context).unwrap();

        // Since the future completes immediately, the queue should now be empty
        assert!(queue.is_empty());
    }

    #[test]
    fn test_run_jobs_returns_first_error_and_keeps_remaining_jobs() {
        let context = rust_jsc::JSContext::new();
        let queue = AsyncJobQueue::new();

        queue.enqueue_promise_job(NativeJob::new(|ctx| {
            Err(JSError::with_message(ctx, "job failed")?)
        }));
        queue.enqueue_promise_job(NativeJob::new(|_ctx| Ok(())));

        let error = queue.run_jobs(&context).unwrap_err();
        assert_eq!(error.message().unwrap().to_string(), "job failed");
        assert_eq!(queue.len(), 1);

        queue.run_jobs(&context).unwrap();
        assert!(queue.is_empty());
    }

    #[test]
    fn test_spawn_non_blocking() {
        // Test that spawn_non_blocking does not prevent exit
        let queue = AsyncJobQueue::new();

        // Enqueue a non-blocking future job
        let future_job: FutureJob = Box::pin(async { NativeJob::new(|_ctx| Ok(())) });
        queue.spawn_non_blocking(future_job);

        assert!(queue.is_empty());
    }

    #[test]
    fn test_spawn_non_blocking_wakes_polled_queue() {
        let mut queue = AsyncJobQueue::new();
        let wake_counter = Arc::new(CountingWake::default());
        let waker = futures::task::waker(wake_counter.clone());
        let mut cx = Context::from_waker(&waker);

        let _ = queue.poll(&mut cx);
        assert_eq!(wake_counter.wakes.load(Ordering::SeqCst), 0);

        let future_job: FutureJob = Box::pin(async { NativeJob::new(|_ctx| Ok(())) });
        queue.spawn_non_blocking(future_job);

        assert!(queue.is_empty());
        assert_eq!(wake_counter.wakes.load(Ordering::SeqCst), 1);
    }
}
