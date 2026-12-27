#[derive(Clone)]
pub struct JsProctectedCallable {
    pub callable: rust_jsc::ProtectedObject,
    pub args: Vec<rust_jsc::JSValue>,
}

impl JsProctectedCallable {
    pub fn new(callable: rust_jsc::JSFunction, args: Vec<rust_jsc::JSValue>) -> Self {
        let callable = rust_jsc::JSObject::from(callable).into_protected();
        Self { callable, args }
    }

    pub fn call(&self) -> rust_jsc::JSResult<rust_jsc::JSValue> {
        self.callable.call(None, self.args.as_slice())
    }
}
