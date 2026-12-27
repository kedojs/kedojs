use futures::channel::oneshot;
use kedo_core::{try_state, ClassTable, ProtoTable};
use kedo_utils::downcast_ref_mut;
use rust_jsc::{
    callback, class::ClassError, constructor, CallbackContext, ConstructorObject,
    JSClass, JSClassAttribute, JSContext, JSError, JSFunction, JSObject, JSResult,
};
use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
};

#[derive(Debug)]
/// One-shot cancellation signal used by fetch and HTTP server operations.
///
/// The receiver is consumed by `wait`, so each signal can be awaited exactly
/// once.
pub struct OneshotSignal {
    receiver: Option<oneshot::Receiver<()>>,
}

impl OneshotSignal {
    /// Creates a signal and its sender half.
    pub fn new() -> (Self, oneshot::Sender<()>) {
        let (sender, receiver) = oneshot::channel();
        (
            Self {
                receiver: Some(receiver),
            },
            sender,
        )
    }

    /// Polls the signal without consuming the receiver.
    pub fn poll_signal(&mut self, cx: &mut Context) -> Poll<Result<(), ()>> {
        if let Some(receiver) = self.receiver.as_mut() {
            match Pin::new(receiver).poll(cx) {
                Poll::Ready(Ok(())) => Poll::Ready(Ok(())),
                Poll::Pending => Poll::Pending,
                Poll::Ready(Err(_)) => Poll::Ready(Err(())),
            }
        } else {
            Poll::Ready(Err(()))
        }
    }

    /// Waits for the signal and consumes the receiver.
    ///
    /// # Errors
    ///
    /// Returns `Err(())` when the receiver was already consumed or the sender
    /// was dropped without signalling.
    pub async fn wait(&mut self) -> Result<(), ()> {
        self.receiver.take().ok_or(())?.await.map_err(|_| ())
    }
}

#[derive(Debug)]
/// JavaScript-visible internal signal resource.
///
/// The private data owns both halves initially. `get_signal` transfers the
/// receiver to a native async operation, while `op_send_signal` consumes the
/// sender so JavaScript can signal cancellation once.
pub struct InternalSignal {
    sender: Option<oneshot::Sender<()>>,
    signal: Option<OneshotSignal>,
}

impl InternalSignal {
    pub const CLASS_NAME: &'static str = "InternalSignal";
    pub const PROTO_NAME: &'static str = "InternalSignalPrototype";

    /// Takes the receiver side of this signal.
    pub fn get_signal(&mut self) -> Option<OneshotSignal> {
        self.signal.take()
    }

    /// Registers the native signal class.
    ///
    /// # Errors
    ///
    /// Returns a class creation error if the JavaScriptCore class cannot be
    /// built.
    pub fn init_class(manaager: &mut ClassTable) -> Result<(), ClassError> {
        let builder = JSClass::builder(Self::CLASS_NAME);
        let class = builder
            .call_as_constructor(Some(Self::constructor))
            .set_attributes(JSClassAttribute::NoAutomaticPrototype.into())
            .build::<InternalSignal>()?;

        manaager.insert::<Self>(class);
        Ok(())
    }

    /// Registers the signal prototype object in the runtime prototype table.
    ///
    /// # Errors
    ///
    /// Returns a class error when the signal class is unavailable.
    pub fn init_proto(
        proto_manager: &mut ProtoTable,
        manager: &mut ClassTable,
        ctx: &JSContext,
    ) -> Result<(), ClassError> {
        let class = manager
            .get::<InternalSignal>()
            .ok_or(ClassError::CreateFailed)?;
        let template_object = class.object::<InternalSignal>(ctx, None);
        proto_manager.insert(InternalSignal::PROTO_NAME.to_string(), template_object);
        Ok(())
    }

    /// Installs the signal constructor template on `scope`.
    ///
    /// # Errors
    ///
    /// Returns a JavaScript error when runtime state or the prototype template
    /// is unavailable.
    pub fn template_object(ctx: &JSContext, scope: &JSObject) -> JSResult<()> {
        let state = try_state(ctx)?;
        let template_object = match state.protos().get(InternalSignal::PROTO_NAME) {
            Some(template_object) => template_object,
            None => {
                return Err(JSError::new_typ(
                    ctx,
                    "InternalSignalPrototype is not defined",
                )?)
            }
        };
        scope.set_property(
            InternalSignal::CLASS_NAME,
            template_object,
            Default::default(),
        )?;
        Ok(())
    }

    #[constructor]
    fn constructor(
        ctx: CallbackContext,
        constructor: ConstructorObject,
    ) -> JSResult<JSObject> {
        let state = try_state(&ctx)?;
        let class = match state.classes().get::<InternalSignal>() {
            Some(class) => class,
            None => {
                return Err(JSError::new_typ(&ctx, "InternalSignal class not found")?)
            }
        };
        let (oneshot_signal, sender) = OneshotSignal::new();
        let internal_signal = InternalSignal {
            sender: Some(sender),
            signal: Some(oneshot_signal),
        };
        let object = class.object::<InternalSignal>(&ctx, Some(internal_signal));

        object.set_prototype(constructor.as_object());
        Ok(object)
    }
}

#[callback]
fn op_send_signal(ctx: CallbackContext, resource_args: JSObject) -> JSResult<()> {
    let Some(mut resource) = downcast_ref_mut::<InternalSignal>(&resource_args) else {
        return Err(JSError::new_typ(&ctx, "Invalid signal resource")?);
    };

    let Some(sender) = resource.sender.take() else {
        return Err(JSError::new_typ(&ctx, "Missing sender")?);
    };

    let _ = sender.send(());
    Ok(())
}

pub fn signal_exports(ctx: &JSContext, exports: &JSObject) -> JSResult<()> {
    let op_send_signal_fn =
        JSFunction::callback(ctx, Some("op_send_signal"), Some(op_send_signal));

    InternalSignal::template_object(ctx, exports)?;

    exports.set_property("op_send_signal", &op_send_signal_fn, Default::default())?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::task::noop_waker;
    use std::task::Context;

    #[test]
    fn test_signal() {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;

        let (mut signal, notifier) = OneshotSignal::new();
        let waker = noop_waker();
        let mut cx = Context::from_waker(&waker);

        let notified = Arc::new(AtomicBool::new(false));
        let notified_clone = Arc::clone(&notified);
        let future = async move {
            signal.wait().await.unwrap();
            notified_clone.store(true, Ordering::SeqCst);
        };

        let mut future = Box::pin(future);
        assert!(!notified.load(Ordering::SeqCst));
        assert_eq!(future.as_mut().poll(&mut cx), Poll::Pending);

        notifier.send(()).unwrap();
        assert!(!notified.load(Ordering::SeqCst));
        assert_eq!(future.as_mut().poll(&mut cx), Poll::Ready(()));
        assert!(notified.load(Ordering::SeqCst));
    }
}
