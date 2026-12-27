use crate::{
    encoding::text_encoding::TextEncodingModule,
    http::{
        fetch::FetchModule, request::FetchRequestOps, server::server_exports,
        url_module::UrlModule,
    },
    signals::signal_exports,
    StreamResourceModule,
};
use kedo_core::{try_state, JsProctectedCallable, ModuleSource};
use rust_jsc::{
    callback, CallbackContext, JSArrayBuffer, JSContext, JSFunction, JSObject, JSResult,
    Rest,
};
use std::time::Duration;

#[callback]
pub fn is_array_buffer_detached(object: JSObject) -> JSResult<bool> {
    let array_buffer = JSArrayBuffer::from_object(object);
    array_buffer.is_detached()
}

#[callback]
pub fn queue_internal_timeout(
    ctx: CallbackContext,
    function: JSFunction,
    timeout: f64,
    args: Rest<rust_jsc::JSValue>,
) -> JSResult<usize> {
    let state = try_state(&ctx)?;
    let timeout = if timeout.is_nan() || timeout <= 0.0 {
        0
    } else {
        timeout.min(u64::MAX as f64) as u64
    };
    let id = state.timers().add_timer(
        Duration::from_millis(timeout),
        kedo_std::TimerType::Timeout,
        JsProctectedCallable::new(function, args.into_vec()),
        Some(true),
    );

    Ok(id)
}

fn exports(ctx: &JSContext) -> JSResult<JSObject> {
    let exports = JSObject::new(ctx);

    let is_array_buffer_detached_fn =
        JSFunction::callback(ctx, Some("is_detached"), Some(is_array_buffer_detached));
    let queue_internal_timeout_fn = JSFunction::callback(
        ctx,
        Some("queue_internal_timeout"),
        Some(queue_internal_timeout),
    );

    exports.set_property(
        "queue_internal_timeout",
        &queue_internal_timeout_fn,
        Default::default(),
    )?;
    exports.set_property(
        "is_array_buffer_detached",
        &is_array_buffer_detached_fn,
        Default::default(),
    )?;

    UrlModule::export(ctx, &exports)?;
    TextEncodingModule::export(ctx, &exports)?;
    StreamResourceModule::export(ctx, &exports)?;
    FetchModule::export(ctx, &exports)?;
    FetchRequestOps::export(ctx, &exports)?;

    server_exports(ctx, &exports)?;
    signal_exports(ctx, &exports)?;

    Ok(exports)
}

pub struct WebModule;

impl ModuleSource for WebModule {
    fn evaluate(&self, ctx: &JSContext, _name: &str) -> JSResult<JSObject> {
        exports(ctx)
    }

    fn name(&self) -> &str {
        "@kedo:op/web"
    }
}

#[cfg(test)]
mod tests {

    use super::*;

    #[test]
    fn test_utils_module() {
        let module = WebModule;
        assert_eq!(module.name(), "@kedo:op/web");
    }
}
