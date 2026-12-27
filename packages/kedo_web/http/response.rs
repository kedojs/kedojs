use super::headers::HeadersMapExt;
use crate::{stream_codec::EncodedStreamResource, DecodedStreamResource};
use bytes::Bytes;
use hyper::Uri;
use kedo_core::try_state;
use kedo_std::{
    BufferChannel, HttpResponse, InternalBodyStream, ResponseBody, StreamDecoder,
    StreamEncoder, UnboundedBufferChannel,
};
use kedo_utils::{downcast_ref_mut, uint8_array_from_bytes};
use rust_jsc::{JSArray, JSContext, JSError, JSObject, JSResult, JSTypedArray, JSValue};
use std::str::FromStr;

pub trait ResponseBodyExt {
    fn from_value(
        ctx: &JSContext,
        headers: &hyper::HeaderMap,
        object: &JSObject,
    ) -> JSResult<ResponseBody>;
}

impl ResponseBodyExt for ResponseBody {
    fn from_value(
        ctx: &JSContext,
        headers: &hyper::HeaderMap,
        object: &JSObject,
    ) -> JSResult<Self> {
        if object.has_property("source") {
            let source = object.get_property("source")?.as_object()?;
            let buffer = JSTypedArray::from(source);
            Ok(ResponseBody::Bytes(Bytes::from(buffer.as_vec()?)))
        } else if object.has_property("stream") {
            let stream_obj = object.get_property("stream")?.as_object()?;
            let mut stream =
                match downcast_ref_mut::<UnboundedBufferChannel<Vec<u8>>>(&stream_obj) {
                    Some(stream) => stream,
                    None => {
                        return Err(JSError::new_typ(
                            ctx,
                            "Response body stream must be a readable stream resource",
                        )?)
                    }
                };
            let reader = match stream.acquire_reader() {
                Some(reader) => reader,
                None => {
                    return Err(JSError::new_typ(
                        ctx,
                        "Response body stream is already locked",
                    )?)
                }
            };

            Ok(ResponseBody::EncodedStream(StreamEncoder::detect(
                InternalBodyStream::new(reader),
                headers,
            )))
        } else {
            Ok(ResponseBody::None)
        }
    }
}

pub trait FetchResponseExt<T> {
    fn to_value(self, ctx: &JSContext) -> JSResult<JSValue>;
    fn from_object(ctx: &JSContext, value: &JSObject) -> JSResult<T>;
}

impl FetchResponseExt<Self> for HttpResponse {
    fn to_value(mut self, ctx: &JSContext) -> JSResult<JSValue> {
        let state = try_state(ctx)?;

        let value = JSObject::new(ctx);
        let urls = JSArray::new_array(
            ctx,
            &self
                .urls()
                .iter()
                .map(|url| JSValue::string(ctx, url.to_string()))
                .collect::<Vec<JSValue>>(),
        )?;

        let status = JSValue::number(ctx, self.status().as_u16() as f64);
        let status_message =
            JSValue::string(ctx, self.status().canonical_reason().unwrap_or(""));

        value.set_property("urls", &urls, Default::default())?;
        value.set_property("status", &status, Default::default())?;
        value.set_property("status_message", &status_message, Default::default())?;

        let headers = self.headers().to_value(ctx)?;
        value.set_property("headers", &headers, Default::default())?;

        match self.take_body() {
            ResponseBody::Bytes(bytes) => {
                let body = uint8_array_from_bytes(ctx, bytes.to_vec())?;
                let body: JSValue = body.into();
                value.set_property("body", &body, Default::default())?;
            }
            ResponseBody::DecodedStream(stream_decoder) => {
                let decoded_stream_class =
                    match state.classes().get::<DecodedStreamResource>() {
                        Some(class) => class,
                        None => {
                            return Err(JSError::new_typ(
                                ctx,
                                "DecodedStreamResource class not found",
                            )?)
                        }
                    };

                let body_object = decoded_stream_class
                    .object::<StreamDecoder>(ctx, Some(stream_decoder));
                value.set_property("body", &body_object, Default::default())?;
            }
            ResponseBody::EncodedStream(stream_encoder) => {
                let encoded_stream_class =
                    match state.classes().get::<EncodedStreamResource>() {
                        Some(class) => class,
                        None => {
                            return Err(JSError::new_typ(
                                ctx,
                                "EncodedStreamResource class not found",
                            )?)
                        }
                    };

                let body_object = encoded_stream_class
                    .object::<StreamEncoder>(ctx, Some(stream_encoder));
                value.set_property("body", &body_object, Default::default())?;
            }
            _ => {}
        };

        Ok(value.into())
    }

    fn from_object(ctx: &JSContext, value: &JSObject) -> JSResult<HttpResponse> {
        let url: String = value.get_property("url")?.as_string()?.to_string();
        let url = match Uri::from_str(url.as_str()) {
            Ok(url) => url,
            Err(_) => return Err(JSError::new_typ(ctx, "Invalid URL")?),
        };

        let status = status_from_object(ctx, value)?;
        let headers = JSArray::new(value.get_property("headers")?.as_object()?);
        let headers = hyper::header::HeaderMap::from_array(ctx, headers)?;
        let body = ResponseBody::from_value(ctx, &headers, value)?;

        let builder = match HttpResponse::builder().status_code(status) {
            Ok(builder) => builder,
            Err(e) => return Err(JSError::new_typ(ctx, e.to_string())?),
        };
        let response = match builder.headers(headers).body(body).url(url).build() {
            Ok(response) => response,
            Err(e) => return Err(JSError::new_typ(ctx, e.to_string())?),
        };
        Ok(response)
    }
}

fn status_from_object(ctx: &JSContext, value: &JSObject) -> JSResult<u16> {
    let status = value.get_property("status")?;
    if !status.is_number() {
        return Err(JSError::new_typ(ctx, "Response status must be a number")?);
    }

    let status = status.as_number()?;
    if !status.is_finite()
        || status.fract() != 0.0
        || status < 0.0
        || status > u16::MAX as f64
    {
        return Err(JSError::new_typ(
            ctx,
            "Response status must be an integer between 0 and 65535",
        )?);
    }

    Ok(status as u16)
}
