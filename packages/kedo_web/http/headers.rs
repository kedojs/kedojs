use rust_jsc::{
    JSArray, JSContext, JSError, JSResult, JSString, JSValue, ProtectedValue,
};
use std::str::FromStr as _;

pub trait HeadersMapExt<T> {
    fn to_value(
        &self,
        ctx: &rust_jsc::JSContext,
    ) -> rust_jsc::JSResult<rust_jsc::JSValue>;
    fn from_array(ctx: &JSContext, value: JSArray) -> JSResult<T>;
}

impl HeadersMapExt<hyper::header::HeaderMap> for hyper::header::HeaderMap {
    fn to_value(
        &self,
        ctx: &rust_jsc::JSContext,
    ) -> rust_jsc::JSResult<rust_jsc::JSValue> {
        let mut response_headers: Vec<JSValue> = vec![];
        let mut protected_headers: Vec<ProtectedValue> = vec![];
        for (key, value) in self.iter() {
            let header_name = key.as_str();
            let key = JSValue::string(ctx, JSString::from(header_name));
            let value = match value.to_str() {
                Ok(value) => JSValue::string(ctx, JSString::from(value)),
                Err(_) => {
                    return Err(JSError::new_typ(
                        ctx,
                        format!("Header value for {header_name} is not valid UTF-8"),
                    )?)
                }
            };
            let header = JSArray::new_array(ctx, &[key, value])?;
            let header: JSValue = header.into();
            protected_headers.push(header.protected());
            response_headers.push(header);
        }

        let headers = JSArray::new_array(ctx, response_headers.as_slice())?;
        drop(protected_headers);
        Ok(headers.into())
    }

    fn from_array(ctx: &JSContext, value: JSArray) -> JSResult<hyper::header::HeaderMap> {
        let length = value.length()? as u32;
        let mut headers = hyper::header::HeaderMap::new();

        for i in 0..length {
            let entry = value.get(i)?;
            if !entry.is_object() {
                return Err(JSError::new_typ(
                    ctx,
                    "Header entry must be an array-like object",
                )?);
            }

            let entry = JSArray::new(entry.as_object()?);
            if entry.length()? as u32 != 2 {
                return Err(JSError::new_typ(
                    ctx,
                    "Header sub-sequence must contain exactly two items",
                )?);
            }

            let key = entry.get(0)?.as_string()?;
            let value = entry.get(1)?.as_string()?;
            let key = key.to_string();
            let value = value.to_string();
            let key = match hyper::header::HeaderName::from_str(key.as_str()) {
                Ok(key) => key,
                Err(error) => return Err(JSError::new_typ(ctx, error.to_string())?),
            };
            let value = match hyper::header::HeaderValue::from_str(value.as_str()) {
                Ok(value) => value,
                Err(error) => return Err(JSError::new_typ(ctx, error.to_string())?),
            };
            headers.append(key, value);
        }

        Ok(headers)
    }
}
