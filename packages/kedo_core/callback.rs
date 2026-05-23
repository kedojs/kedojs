use rust_jsc::{JSFunction, JSResult, JSValue, ProtectedValue};

#[derive(Clone)]
pub struct ProtectedCallable {
    pub callable: JSFunction,
    pub args: Vec<JSValue>,
    _callable_protection: ProtectedValue,
    _arg_protections: Vec<ProtectedValue>,
}

impl ProtectedCallable {
    pub fn new(callable: JSFunction, args: Vec<JSValue>) -> Self {
        let callable_protection = callable.protected();
        let arg_protections = args.iter().map(JSValue::protected).collect();

        Self {
            callable,
            args,
            _callable_protection: callable_protection,
            _arg_protections: arg_protections,
        }
    }

    pub fn call(&self) -> JSResult<JSValue> {
        self.callable.call(None, self.args.as_slice())
    }
}

#[deprecated(
    since = "1.0.0",
    note = "use ProtectedCallable; this misspelled alias will be removed"
)]
pub type JsProctectedCallable = ProtectedCallable;
