use super::headers::HeadersMapExt;
use crate::DecodedStreamResource;
use bytes::Bytes;
use kedo_core::{define_exports, try_state};
use kedo_macros::js_class;
use kedo_std::{
    BufferChannel, FetchError, HttpRequest, HttpRequestBuilder, HttpRequestEvent,
    IncomingBodyStream, RequestBody, RequestRedirect, StreamDecoder,
    UnboundedBufferChannel,
};
use kedo_utils::{downcast_ref, downcast_ref_mut, uint8_array_from_bytes};
use rust_jsc::{
    callback, CallbackContext, JSArray, JSContext, JSError, JSObject, JSResult,
    JSTypedArray, JSValue,
};

/// Converts JavaScript request-like values into native HTTP requests.
pub trait HttpRequestExt {
    /// Builds a native request from a JavaScript request object.
    ///
    /// # Errors
    ///
    /// Returns a JavaScript error when required request fields are missing or
    /// invalid.
    fn from_value(value: &JSValue, ctx: &JSContext) -> JSResult<HttpRequest>;
    #[allow(unused)]
    /// Builds a native request from an incoming HTTP request event.
    fn from_event(value: HttpRequestEvent) -> Result<HttpRequest, FetchError>;
}

impl HttpRequestExt for HttpRequest {
    fn from_value(value: &JSValue, ctx: &JSContext) -> JSResult<HttpRequest> {
        if !value.is_object() {
            return Err(JSError::new_typ(ctx, "Request must be an object")?);
        }

        let request = value.as_object()?;
        let method = request.get_property("method")?.as_string()?.to_string();
        let url = request.get_property("url")?.as_string()?.to_string();
        let redirect = redirect_from_object(&request, ctx)?;
        let keep_alive = keep_alive_from_object(&request, ctx)?;
        let uri = match url.parse::<hyper::Uri>() {
            Ok(uri) => uri,
            Err(_) => return Err(JSError::new_typ(ctx, "Invalid URL")?),
        };
        let header_list = request.get_property("header_list")?.as_object()?;

        let headers = hyper::HeaderMap::from_array(ctx, JSArray::new(header_list))?;
        let body = RequestBody::from_object(ctx, &request)?;
        let request = match HttpRequestBuilder::new()
            .method(method)
            .uri(uri)
            .headers(headers)
            .keep_alive(keep_alive)
            .redirect(redirect)
            .body(body)
            .build()
        {
            Ok(request) => request,
            Err(_) => return Err(JSError::new_typ(ctx, "Invalid request")?),
        };

        Ok(request)
    }

    fn from_event(value: HttpRequestEvent) -> Result<HttpRequest, FetchError> {
        // Clone necessary parts before consuming the body
        let method = value.req.method().clone();
        let uri = value.req.uri().clone();
        let headers = value.req.headers().clone();

        // check keep alive from headers
        let keep_alive = headers
            .get("connection")
            .map(|value| value.to_str().unwrap_or("").to_lowercase() == "keep-alive")
            .unwrap_or(false);

        let body_stream = IncomingBodyStream::new(value.req.into_body());
        let decoded_body = StreamDecoder::detect_encoding(body_stream, &headers);

        let request = HttpRequestBuilder::new()
            .method(method.to_string())
            .uri(uri)
            .headers(headers)
            .keep_alive(keep_alive)
            .body(RequestBody::Stream(Some(decoded_body)))
            .build()
            .map_err(|e| FetchError {
                message: "Failed to build fetch request".into(),
                inner: Some(e.into()),
            })?;
        Ok(request)
    }
}

fn redirect_from_object(
    request: &JSObject,
    ctx: &JSContext,
) -> JSResult<RequestRedirect> {
    let redirect = request.get_property("redirect")?;
    if redirect.is_undefined() || redirect.is_null() {
        return Ok(RequestRedirect::Follow);
    }

    if !redirect.is_number() {
        return Err(JSError::new_typ(
            ctx,
            "Request redirect must be 0 (follow), 1 (error), or 2 (manual)",
        )?);
    }

    let redirect = redirect.as_number()?;
    if !redirect.is_finite()
        || redirect.fract() != 0.0
        || !(0.0..=2.0).contains(&redirect)
    {
        return Err(JSError::new_typ(
            ctx,
            "Request redirect must be 0 (follow), 1 (error), or 2 (manual)",
        )?);
    }

    match redirect as u8 {
        0 => Ok(RequestRedirect::Follow),
        1 => Ok(RequestRedirect::Error),
        2 => Ok(RequestRedirect::Manual),
        _ => Err(JSError::new_typ(
            ctx,
            "Request redirect must be 0 (follow), 1 (error), or 2 (manual)",
        )?),
    }
}

fn keep_alive_from_object(request: &JSObject, ctx: &JSContext) -> JSResult<bool> {
    let keep_alive = request.get_property("keep_alive")?;
    if keep_alive.is_undefined() || keep_alive.is_null() {
        return Ok(false);
    }

    if !keep_alive.is_boolean() {
        return Err(JSError::new_typ(
            ctx,
            "Request keep_alive must be a boolean",
        )?);
    }

    Ok(keep_alive.as_boolean())
}

/// Converts native request bodies to and from JavaScript-visible body objects.
pub trait RequestBodyExt {
    /// Converts a native request body into a JavaScript object.
    ///
    /// # Errors
    ///
    /// Returns a JavaScript error if object or typed-array construction fails.
    fn to_object(self, ctx: &JSContext) -> JSResult<Option<JSObject>>;
    /// Converts a JavaScript body object into a native request body.
    ///
    /// # Errors
    ///
    /// Returns a JavaScript error when typed-array extraction or stream access
    /// fails.
    fn from_object(ctx: &JSContext, obj: &JSObject) -> Result<RequestBody, JSError>;
}

impl RequestBodyExt for RequestBody {
    fn to_object(self, ctx: &JSContext) -> JSResult<Option<JSObject>> {
        match self {
            RequestBody::None => Ok(None),
            RequestBody::Bytes(bytes) => {
                let buffer = uint8_array_from_bytes(ctx, bytes.to_vec())?;
                Ok(Some(buffer.into()))
            }
            RequestBody::Stream(Some(stream)) => {
                let state = try_state(ctx)?;
                let class = match state.classes().get::<DecodedStreamResource>() {
                    Some(class) => class,
                    None => {
                        return Err(JSError::new_typ(
                            ctx,
                            "DecodedStreamResource class not found",
                        )?)
                    }
                };

                let body_object = class.object::<StreamDecoder>(ctx, Some(stream));
                Ok(Some(body_object))
            }
            RequestBody::Stream(None) => Ok(None),
        }
    }

    fn from_object(ctx: &JSContext, obj: &JSObject) -> Result<RequestBody, JSError> {
        if obj.has_property("source") {
            let source = obj.get_property("source")?.as_object()?;
            let buffer = JSTypedArray::from(source);
            Ok(RequestBody::Bytes(Bytes::from(buffer.as_vec()?)))
        } else if obj.has_property("stream") {
            let stream_obj = obj.get_property("stream")?.as_object()?;
            let mut stream =
                match downcast_ref_mut::<UnboundedBufferChannel<Vec<u8>>>(&stream_obj) {
                    Some(stream) => stream,
                    None => {
                        return Err(JSError::new_typ(
                            ctx,
                            "Request body stream must be a readable stream resource",
                        )?)
                    }
                };
            let reader = match stream.acquire_reader() {
                Some(reader) => reader,
                None => {
                    return Err(JSError::new_typ(
                        ctx,
                        "Request body stream is already locked",
                    )?)
                }
            };
            Ok(RequestBody::Stream(Some(StreamDecoder::internal_stream(
                reader,
            ))))
        } else {
            Ok(RequestBody::None)
        }
    }
}

/// JavaScript-visible fetch request resource.
///
/// The private data is an owned native `HttpRequest`. It is used for the fetch
/// API surface and must stay on the JavaScript thread.
#[js_class(
    resource = HttpRequest,
)]
pub struct FetchRequestResource {}

/// JavaScript-visible HTTP request resource for server request events.
///
/// The private data is an owned native `HttpRequest` created from an incoming
/// request event. Body streams are converted into internal decoded stream
/// resources when exposed to JavaScript.
#[js_class(
    resource = HttpRequest,
)]
pub struct HttpRequestResource {}

#[callback]
fn op_http_request_method(ctx: CallbackContext, request: JSObject) -> JSResult<String> {
    let client = downcast_ref::<HttpRequest>(&request);
    let method = match client {
        Some(client) => client.method().to_string(),
        None => return Err(JSError::new_typ(&ctx, "[Op:Method] Invalid request")?),
    };

    Ok(method)
}

#[callback]
fn op_http_request_uri(ctx: CallbackContext, request: JSObject) -> JSResult<String> {
    let client = downcast_ref::<HttpRequest>(&request);
    let uri = match client {
        Some(client) => client.uri().to_string(),
        None => return Err(JSError::new_typ(&ctx, "[Op:Uri] Invalid request")?),
    };

    // if doesn't have authority, and scheme add them
    if !uri.contains("://") {
        return Ok(format!("http://localhost{}", uri));
    }

    Ok(uri)
}

#[callback]
fn op_http_request_headers(ctx: CallbackContext, request: JSObject) -> JSResult<JSValue> {
    let client = downcast_ref::<HttpRequest>(&request);
    let headers = match client {
        Some(client) => client.headers().to_value(&ctx)?,
        None => return Err(JSError::new_typ(&ctx, "[Op:Headers] Invalid request")?),
    };

    Ok(headers)
}

#[callback]
fn op_http_request_keep_alive(ctx: CallbackContext, request: JSObject) -> JSResult<bool> {
    let client = downcast_ref::<HttpRequest>(&request);
    let keep_alive = match client {
        Some(client) => client.keep_alive(),
        None => return Err(JSError::new_typ(&ctx, "[Op:KeepAlive] Invalid request")?),
    };

    Ok(keep_alive)
}

#[callback]
fn op_http_request_redirect(ctx: CallbackContext, request: JSObject) -> JSResult<u32> {
    let client = downcast_ref::<HttpRequest>(&request);
    let redirect: u8 = match client {
        Some(client) => client.redirect().into(),
        None => return Err(JSError::new_typ(&ctx, "[Op:Redirect] Invalid request")?),
    };

    Ok(redirect as u32)
}

#[callback]
fn op_http_request_redirect_count(
    ctx: CallbackContext,
    request: JSObject,
) -> JSResult<u32> {
    let client = downcast_ref::<HttpRequest>(&request);
    let redirect_count = match client {
        Some(client) => client.redirect_count(),
        None => {
            return Err(JSError::new_typ(
                &ctx,
                "[Op:RedirectCount] Invalid request",
            )?)
        }
    };

    Ok(redirect_count as u32)
}

#[callback]
fn op_http_request_body(ctx: CallbackContext, request: JSObject) -> JSResult<JSValue> {
    let client = downcast_ref_mut::<HttpRequest>(&request);
    let mut client = match client {
        Some(client) => client,
        None => return Err(JSError::new_typ(&ctx, "[Op:Body] Invalid request")?),
    };

    if let Some(object) = client.take_body().to_object(&ctx)? {
        return Ok(object.into());
    }

    Ok(JSValue::null(&ctx))
}

pub struct FetchRequestOps {}

define_exports!(
    FetchRequestOps,
    @template[],
    @function[
        op_http_request_method,
        op_http_request_uri,
        op_http_request_headers,
        op_http_request_keep_alive,
        op_http_request_redirect,
        op_http_request_redirect_count,
        op_http_request_body,
    ]
);

#[cfg(test)]
mod tests {}
