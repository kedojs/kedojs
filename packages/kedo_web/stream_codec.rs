use futures::StreamExt;
use kedo_core::{enqueue_job, native_job, try_state};
use kedo_macros::js_class;
use kedo_std::{StreamDecoder, StreamEncoder};
use kedo_utils::{
    js_error, js_error_typ, js_undefined, uint8_array_from_bytes, InFlightPrivateData,
};
use rust_jsc::{
    callback, CallbackContext, JSError, JSFunction, JSObject, JSResult, JSValue,
    ProtectedObject,
};

/// JavaScript-visible decoded stream resource.
///
/// The private data is a `StreamDecoder`. `op_read_decoded_stream` temporarily
/// removes it with `InFlightPrivateData`, reads the next decoded chunk, restores
/// the decoder, and only then calls back into JavaScript.
#[js_class(
    resource = StreamDecoder,
)]
pub struct DecodedStreamResource {}

#[callback]
pub fn op_read_decoded_stream(
    ctx: CallbackContext,
    resource: JSObject,
    callback: JSFunction,
) -> JSResult<()> {
    let callback = ProtectedObject::new(callback.into());
    let state = try_state(&ctx)?;
    let mut decoded_stream: InFlightPrivateData<StreamDecoder> =
        match InFlightPrivateData::take(resource) {
            Ok(stream) => stream,
            Err(error) => {
                return Err(js_error_typ!(
                    &ctx,
                    format!("[Op:ReadDecoded] Invalid internal resource: {error}")
                ))
            }
        };

    enqueue_job!(state, async move {
        let Some(decoded_stream_inner) = decoded_stream.data_mut() else {
            return native_job!("op_read_decoded_stream", move |ctx| {
                Err(js_error_typ!(
                    &ctx,
                    "[Op:ReadDecoded] Resource state missing"
                ))
            });
        };
        let result = decoded_stream_inner.next().await;
        native_job!("op_read_decoded_stream", move |ctx| {
            if let Err(error) = decoded_stream.restore() {
                return Err(js_error_typ!(
                    &ctx,
                    format!("[Op:ReadDecoded] Failed to restore resource state: {error}")
                ));
            }

            match result {
                Some(Ok(bytes)) => {
                    let chunk = uint8_array_from_bytes(ctx, bytes.to_vec())?.into();
                    callback.call(None, &[js_undefined!(&ctx), chunk])?;
                }
                Some(Err(err)) => {
                    let error = js_error!(ctx, err.message);
                    callback.call(None, &[error.into()])?;
                }
                None => {
                    callback.call(None, &[])?;
                }
            }
            Ok(())
        })
    });

    Ok(())
}

/// JavaScript-visible encoded stream resource.
///
/// The private data is a `StreamEncoder`. It is currently a resource shell for
/// future encoded stream operations; add lifecycle tests before exposing new
/// JS-visible methods on it.
#[js_class(
    resource = StreamEncoder,
    proto = "EncodedStreamResourcePrototype",
)]
pub struct EncodedStreamResource {}
