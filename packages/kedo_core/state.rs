use crate::{
    callback::JsProctectedCallable, class_table::ClassTable, modules::CoreModuleLoader,
    proto_table::ProtoTable, AsyncJobQueue,
};
use kedo_std::TimerQueue;
use rust_jsc::{JSContext, JSError, JSResult, PrivateDataRef};
use std::{cell::RefCell, rc::Rc};

/// Enqueues an async operation on the runtime job queue.
///
/// The future must not touch JavaScriptCore handles while it is polled. It
/// should return a `NativeJob` that receives the JS-thread `JSContext` when the
/// completion is ready to update JavaScript-visible state.
#[macro_export]
macro_rules! enqueue_job {
    ($state:expr, $future:expr) => {
        $state.job_queue().borrow().spawn(Box::pin($future));
    };
}

/// JavaScript-thread-local runtime state installed on a KedoJS context.
///
/// `CoreState` intentionally uses `Rc` rather than `Arc`: job queues, module
/// loader state, timers, classes, prototypes, and protected callbacks are owned
/// by the JavaScript thread. Cross-thread work must move plain Rust data and
/// schedule a native job back onto the runtime before touching JavaScriptCore.
pub struct CoreState {
    job_queue: Rc<RefCell<AsyncJobQueue>>,
    module_loader: Rc<RefCell<CoreModuleLoader>>,
    timer_queue: Rc<TimerQueue<JsProctectedCallable>>,
    class_manager: Rc<ClassTable>,
    proto_manager: Rc<ProtoTable>,
}

impl Clone for CoreState {
    fn clone(&self) -> Self {
        CoreState {
            job_queue: self.job_queue.clone(),
            module_loader: self.module_loader.clone(),
            timer_queue: self.timer_queue.clone(),
            class_manager: self.class_manager.clone(),
            proto_manager: self.proto_manager.clone(),
        }
    }
}

impl CoreState {
    /// Creates runtime state from its owned JS-thread components.
    ///
    /// The returned state is cheap to clone because every field is an `Rc`
    /// handle to the same per-context state. Cloning it does not make the state
    /// thread-safe.
    pub fn new(
        job_queue: AsyncJobQueue,
        timer_queue: TimerQueue<JsProctectedCallable>,
        manager: ClassTable,
        proto: ProtoTable,
        module_loader: CoreModuleLoader,
    ) -> CoreState {
        CoreState {
            job_queue: Rc::new(RefCell::new(job_queue)),
            module_loader: Rc::new(RefCell::new(module_loader)),
            timer_queue: Rc::new(timer_queue),
            class_manager: Rc::new(manager),
            proto_manager: Rc::new(proto),
        }
    }

    /// Returns the timer queue for this JavaScript thread.
    pub fn timers(&self) -> &TimerQueue<JsProctectedCallable> {
        &self.timer_queue
    }

    /// Returns the async job queue handle.
    ///
    /// Futures in this queue may run async Rust work, but any JavaScriptCore
    /// interaction must happen from the `NativeJob` run by the runtime loop.
    pub fn job_queue(&self) -> &Rc<RefCell<AsyncJobQueue>> {
        &self.job_queue
    }

    /// Returns the class table used for native JS class construction.
    pub fn classes(&self) -> &Rc<ClassTable> {
        &self.class_manager
    }

    /// Returns the prototype table used during runtime initialization.
    pub fn protos(&self) -> &Rc<ProtoTable> {
        &self.proto_manager
    }

    /// Returns the runtime module loader state.
    ///
    /// Module resolution policy is KedoJS runtime policy and must stay on the
    /// JavaScript thread.
    pub fn module_loader(&self) -> &Rc<RefCell<CoreModuleLoader>> {
        &self.module_loader
    }
}

/// Borrows the KedoJS runtime state installed on `context`.
///
/// # Errors
///
/// Returns a JavaScript `TypeError` when the context does not contain KedoJS
/// runtime state. Native callbacks should propagate this error instead of
/// panicking or assuming they were invoked by the right runtime.
pub fn try_state(context: &JSContext) -> JSResult<PrivateDataRef<'_, CoreState>> {
    match context.get_shared_data::<CoreState>() {
        Some(state) => Ok(state),
        None => Err(JSError::new_typ(
            context,
            "Kedo runtime state is not installed on this JavaScript context",
        )?),
    }
}
