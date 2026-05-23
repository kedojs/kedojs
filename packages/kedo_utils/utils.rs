use rust_jsc::{JSContext, JSError, JSObject, PrivateDataMut};

#[macro_export]
macro_rules! js_error {
    ($ctx:expr, $msg:expr) => {{
        JSError::with_message($ctx, $msg)?
    }};
}

#[macro_export]
macro_rules! js_error_typ {
    ($ctx:expr, $msg:expr) => {{
        JSError::new_typ($ctx, $msg)?
    }};
}

#[macro_export]
macro_rules! js_undefined {
    ($ctx:expr) => {
        JSValue::undefined($ctx)
    };
}

#[macro_export]
macro_rules! js_null {
    ($ctx:expr) => {
        JSValue::null($ctx)
    };
}

pub fn downcast_ref<T: 'static>(this: &JSObject) -> Option<PrivateDataMut<'_, T>> {
    this.get_private_data_mut::<T>()
}

pub fn map_err_from_option<T>(ctx: &JSContext, value: Option<T>) -> Result<T, JSError> {
    match value {
        Some(value) => Ok(value),
        None => Err(JSError::new_typ(ctx, "Expected 1 argument")?),
    }
}
