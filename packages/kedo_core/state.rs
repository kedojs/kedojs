use crate::{
    callback::ProtectedCallable, class_table::ClassTable, modules::CoreModuleLoader,
    proto_table::ProtoTable, AsyncJobQueue,
};
use kedo_std::TimerQueue;
use rust_jsc::PrivateDataRef;
use std::{cell::RefCell, rc::Rc, sync::Arc};

#[macro_export]
macro_rules! enqueue_job {
    ($state:expr, $future:expr) => {
        $state.job_queue().borrow().spawn(Box::pin($future));
    };
}

pub struct CoreState {
    job_queue: Arc<RefCell<AsyncJobQueue>>,
    module_loader: Rc<RefCell<CoreModuleLoader>>,
    timer_queue: Arc<TimerQueue<ProtectedCallable>>,
    class_manager: Arc<ClassTable>,
    proto_manager: Arc<ProtoTable>,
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
    pub fn new(
        job_queue: AsyncJobQueue,
        timer_queue: TimerQueue<ProtectedCallable>,
        manager: ClassTable,
        proto: ProtoTable,
        module_loader: CoreModuleLoader,
    ) -> CoreState {
        CoreState {
            job_queue: Arc::new(RefCell::new(job_queue)),
            module_loader: Rc::new(RefCell::new(module_loader)),
            timer_queue: Arc::new(timer_queue),
            class_manager: Arc::new(manager),
            proto_manager: Arc::new(proto),
        }
    }

    pub fn timers(&self) -> &TimerQueue<ProtectedCallable> {
        &self.timer_queue
    }

    pub fn job_queue(&self) -> &Arc<RefCell<AsyncJobQueue>> {
        &self.job_queue
    }

    pub fn classes(&self) -> &Arc<ClassTable> {
        &self.class_manager
    }

    pub fn protos(&self) -> &Arc<ProtoTable> {
        &self.proto_manager
    }

    pub fn module_loader(&self) -> &Rc<RefCell<CoreModuleLoader>> {
        &self.module_loader
    }
}

pub fn downcast_state(
    context: &rust_jsc::JSContext,
) -> PrivateDataRef<'_, Box<CoreState>> {
    context
        .get_shared_data::<Box<CoreState>>()
        .expect("state not found")
}
