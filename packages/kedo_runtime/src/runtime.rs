use futures::future::poll_fn;
use kedo_console::Console;
use kedo_core::{
    AsyncJobQueue, ClassTable, CoreModuleLoader, CoreState, JobQueue, ModuleSource,
    ProtoTable,
};
use kedo_fs::FileSystemModuleLoader;
use kedo_std::TimerQueue;
use kedo_timers::Timer;
use kedo_utils::JSGlobalObject;
use kedo_web::{
    DecodedStreamResource, EncodingTextDecoder, FetchClientResource,
    FetchRequestResource, HttpRequestResource, InternalSignal,
    NetworkBufferChannelReaderResource, ReadableStreamResource,
    ReadableStreamResourceReader, RequestEventResource, UnboundedReadableStreamResource,
    UnboundedReadableStreamResourceReader, UrlRecord, WebModule,
};
use rust_jsc::{
    callback, uncaught_exception, uncaught_exception_event_loop, CallbackContext,
    JSContext, JSError, JSFunction, JSGlobalContext, JSObject, JSResult, JSString,
    JSValue, PrivateDataSetStatus, Rest, UnhandledRejectionHandler,
};
use std::fmt::Debug;
use std::task::{Context, Poll};

/// KedoJS runtime instance owning one JavaScriptCore global context.
///
/// `Runtime` is a JavaScript-thread object. It owns the `JSGlobalContext`,
/// installs `CoreState` as shared data, and drives timers and native jobs from
/// its event loop. Do not move JavaScriptCore handles from this runtime to Tokio
/// worker threads; async workers must send plain Rust data back through the job
/// queue.
pub struct Runtime {
    _unhandled_rejection_handler: UnhandledRejectionHandler,
    state: CoreState,
    context: JSGlobalContext,
}

impl Runtime {
    /// Creates a KedoJS runtime with web, filesystem, timer, console, and module
    /// bindings installed.
    ///
    /// # Errors
    ///
    /// Returns a JavaScript error if class/prototype creation, runtime-state
    /// installation, module-loader setup, global initialization, or unhandled
    /// rejection handler setup fails.
    pub fn new() -> JSResult<Self> {
        let context = JSContext::new();
        let timer_queue = TimerQueue::new();
        let job_queue = AsyncJobQueue::new();
        let mut class_table = ClassTable::new();
        let mut proto_table = ProtoTable::new();
        let mut module_loader = CoreModuleLoader::default();

        Self::init_class(&context, &mut class_table)?;
        Self::init_proto(&mut proto_table, &mut class_table, &context)?;
        Self::init_module_loaders(&mut module_loader);

        let unhandled_rejection = JSFunction::callback(
            &context,
            Some("unhandled_rejection"),
            Some(Self::unhandled_rejection),
        );
        let unhandled_rejection = JSObject::from(unhandled_rejection);
        let unhandled_rejection_handler =
            context.set_unhandled_rejection_handler(&unhandled_rejection)?;
        context.set_uncaught_exception_handler(Some(Self::uncaught_exception));
        context.set_uncaught_exception_at_event_loop_callback(Some(
            Self::uncaught_exception_event_loop,
        ));

        let state = CoreState::new(
            job_queue,
            timer_queue,
            class_table,
            proto_table,
            module_loader,
        );
        match context.set_shared_data(state.clone()) {
            PrivateDataSetStatus::Set => {}
            status => {
                return Err(JSError::new_typ(
                    &context,
                    format!("failed to install KedoJS runtime state: {status:?}"),
                )?);
            }
        }
        let runtime = Runtime {
            _unhandled_rejection_handler: unhandled_rejection_handler,
            state,
            context,
        };

        runtime.init_module()?;
        Ok(runtime)
    }

    /// Adds a custom module loader to the runtime.
    ///
    /// The loader is runtime policy and is borrowed on the JavaScript thread
    /// during module resolution.
    pub fn add_loader(&self, loader: impl kedo_core::ModuleLoader + 'static) {
        let mut module_loader = self.state.module_loader().borrow_mut();
        module_loader.add_loader(loader);
    }

    /// Evaluates an ECMAScript module from a filesystem path.
    ///
    /// # Errors
    ///
    /// Returns a JavaScriptCore error when module loading, linking, or
    /// evaluation fails.
    pub fn evaluate_module(&self, filename: &str) -> JSResult<JSValue> {
        self.context.evaluate_module(filename)
    }

    #[callback]
    fn unhandled_rejection(ctx: CallbackContext, args: Rest<JSValue>) -> JSResult<()> {
        let reason = match args.first() {
            Some(reason) => reason,
            None => return Err(JSError::new_typ(&ctx, "missing rejection reason")?),
        };
        let promise = args
            .get(1)
            .and_then(|value| value.as_string().ok())
            .map(|value| value.to_string())
            .unwrap_or_else(|| "<unknown promise>".to_string());
        let error = JSError::from(reason.as_object()?);
        let stack = error
            .stack()
            .map(|stack| stack.to_string())
            .unwrap_or_else(|_| "<stack unavailable>".to_string());
        println!(
            "Error unhandled: {} - {}",
            promise,
            stack,
            // args.len()
        );
        Ok(())
    }

    #[uncaught_exception]
    fn uncaught_exception(_ctx: JSContext, _filename: JSString, exception: JSValue) {
        let message = exception
            .as_string()
            .map(|message| message.to_string())
            .unwrap_or_else(|_| format!("{exception:?}"));
        println!("Uncaught exception: {:?}", message);
    }

    #[uncaught_exception_event_loop]
    fn uncaught_exception_event_loop(_ctx: JSContext, exception: JSValue) {
        let message = exception
            .as_string()
            .map(|message| message.to_string())
            .unwrap_or_else(|_| format!("{exception:?}"));
        println!("Uncaught exception in event loop: {:?}", message);
    }

    /// Evaluates an ECMAScript module from source text.
    ///
    /// `source_url` is used by JavaScriptCore for diagnostics and debugger
    /// metadata.
    ///
    /// # Errors
    ///
    /// Returns a JavaScriptCore error when parsing, loading, linking, or
    /// evaluation fails.
    pub fn evaluate_module_from_source(
        &self,
        source: &str,
        source_url: &str,
        starting_line_number: Option<i32>,
    ) -> JSResult<JSValue> {
        self.context
            .evaluate_module_from_source(source, source_url, starting_line_number)
    }

    fn init_module_loaders(module_loader: &mut CoreModuleLoader) {
        module_loader.add_source(WebModule);
        module_loader.add_source(FileSystemModuleLoader);
    }

    /// Registers a synthetic module source and reloads module keys.
    ///
    /// # Errors
    ///
    /// Returns a JavaScriptCore error if synthetic-module registration fails.
    pub fn add_source(&self, source: impl ModuleSource + 'static) -> JSResult<()> {
        let mut module_loader = self.state.module_loader().borrow_mut();
        module_loader.add_source(source);
        module_loader.reload_module_keys(&self.context)
    }

    fn init_module(&self) -> JSResult<()> {
        self.state
            .module_loader()
            .borrow_mut()
            .init(&self.context)?;
        Console::init_globals(&self.context)?;
        Timer::init_globals(&self.context)?;
        let kedo = JSObject::new(&self.context);

        self.context
            .global_object()
            .set_property("Kedo", &kedo, Default::default())?;
        Ok(())
    }

    fn init_class(ctx: &JSContext, class_manager: &mut ClassTable) -> JSResult<()> {
        UrlRecord::init_class(class_manager)
            .map_err(|error| Self::class_init_error(ctx, "UrlRecord", error))?;
        EncodingTextDecoder::init_class(class_manager)
            .map_err(|error| Self::class_init_error(ctx, "EncodingTextDecoder", error))?;
        ReadableStreamResourceReader::init_class(class_manager).map_err(|error| {
            Self::class_init_error(ctx, "ReadableStreamResourceReader", error)
        })?;
        UnboundedReadableStreamResourceReader::init_class(class_manager).map_err(
            |error| {
                Self::class_init_error(
                    ctx,
                    "UnboundedReadableStreamResourceReader",
                    error,
                )
            },
        )?;
        FetchClientResource::init_class(class_manager)
            .map_err(|error| Self::class_init_error(ctx, "FetchClientResource", error))?;
        InternalSignal::init_class(class_manager)
            .map_err(|error| Self::class_init_error(ctx, "InternalSignal", error))?;
        FetchRequestResource::init_class(class_manager).map_err(|error| {
            Self::class_init_error(ctx, "FetchRequestResource", error)
        })?;
        HttpRequestResource::init_class(class_manager)
            .map_err(|error| Self::class_init_error(ctx, "HttpRequestResource", error))?;
        ReadableStreamResource::init_class(class_manager).map_err(|error| {
            Self::class_init_error(ctx, "ReadableStreamResource", error)
        })?;
        UnboundedReadableStreamResource::init_class(class_manager).map_err(|error| {
            Self::class_init_error(ctx, "UnboundedReadableStreamResource", error)
        })?;
        DecodedStreamResource::init_class(class_manager).map_err(|error| {
            Self::class_init_error(ctx, "DecodedStreamResource", error)
        })?;
        RequestEventResource::init_class(class_manager).map_err(|error| {
            Self::class_init_error(ctx, "RequestEventResource", error)
        })?;
        NetworkBufferChannelReaderResource::init_class(class_manager).map_err(
            |error| {
                Self::class_init_error(ctx, "NetworkBufferChannelReaderResource", error)
            },
        )?;
        Ok(())
    }

    fn class_init_error(ctx: &JSContext, class_name: &str, error: impl Debug) -> JSError {
        JSError::new_typ(ctx, format!("failed to init {class_name}: {error:?}"))
            .unwrap_or_else(|fallback| fallback)
    }

    fn init_proto(
        proto_table: &mut ProtoTable,
        class_table: &mut ClassTable,
        ctx: &JSContext,
    ) -> JSResult<()> {
        UrlRecord::init_proto(proto_table, class_table, ctx)
            .map_err(|error| Self::class_init_error(ctx, "UrlRecord prototype", error))?;
        ReadableStreamResource::init_proto(proto_table, class_table, ctx).map_err(
            |error| {
                Self::class_init_error(ctx, "ReadableStreamResource prototype", error)
            },
        )?;
        UnboundedReadableStreamResource::init_proto(proto_table, class_table, ctx)
            .map_err(|error| {
                Self::class_init_error(
                    ctx,
                    "UnboundedReadableStreamResource prototype",
                    error,
                )
            })?;
        EncodingTextDecoder::init_proto(proto_table, class_table, ctx).map_err(
            |error| Self::class_init_error(ctx, "EncodingTextDecoder prototype", error),
        )?;
        InternalSignal::init_proto(proto_table, class_table, ctx).map_err(|error| {
            Self::class_init_error(ctx, "InternalSignal prototype", error)
        })?;
        Ok(())
    }

    /// Returns the JavaScriptCore context owned by this runtime.
    ///
    /// The returned reference is JS-thread-affine and must not be stored in
    /// cross-thread work.
    pub fn context(&self) -> &JSContext {
        &self.context
    }

    /// Evaluates a script in this runtime.
    ///
    /// # Errors
    ///
    /// Returns a JavaScriptCore error when parsing or evaluation fails.
    pub fn evaluate_script(&self, script: &str, line: Option<i32>) -> JSResult<JSValue> {
        self.context.evaluate_script(script, line)
    }

    /// Links and evaluates a previously loaded module by module key.
    ///
    /// # Errors
    ///
    /// Returns a JavaScriptCore error when linking or evaluation fails.
    pub fn link_and_evaluate(&self, key: &str) -> JSResult<JSValue> {
        self.context.link_and_evaluate_module(key)
    }

    /// Checks whether `script` parses successfully.
    ///
    /// # Errors
    ///
    /// Returns a JavaScriptCore error if syntax checking itself fails.
    pub fn check_syntax(&self, script: &str, line: Option<i32>) -> JSResult<bool> {
        self.context.check_syntax(script, line.unwrap_or(0))
    }

    fn run_event_loop(&mut self, cx: &mut Context<'_>) -> Poll<JSResult<()>> {
        let callbaks = self.state.timers().poll_timers(cx);
        if let Poll::Ready(callbaks) = callbaks {
            for callback in callbaks {
                if let Err(error) = callback.call() {
                    return Poll::Ready(Err(error));
                };
            }
        }

        let job_queue_result = {
            let mut job_queue = self.state.job_queue().borrow_mut();
            let _ = job_queue.poll(cx);
            job_queue
                .run_jobs(&self.context)
                .map(|()| job_queue.is_empty())
        };
        let job_queue_idle = match job_queue_result {
            Ok(is_empty) => is_empty,
            Err(error) => return Poll::Ready(Err(error)),
        };

        if job_queue_idle && !self.state.timers().has_blocking_timers() {
            Poll::Ready(Ok(()))
        } else {
            Poll::Pending
        }
    }

    /// Runs a full JavaScriptCore garbage collection for this runtime.
    pub fn garbage_collect(&self) {
        self.context.garbage_collect();
    }

    /// Returns JavaScriptCore memory-usage information as a JavaScript object.
    pub fn get_memory_usage(&self) -> JSObject {
        self.context.get_memory_usage()
    }

    /// Drives the runtime event loop until no blocking jobs or timers remain.
    ///
    /// This polls timers and async completions, then runs ready native jobs on
    /// the JavaScript thread.
    pub async fn idle(&mut self) -> JSResult<()> {
        poll_fn(|cx| self.run_event_loop(cx)).await
    }
}
