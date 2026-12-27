use kedo_core::{define_exports, enqueue_job, native_job, try_state};
use kedo_macros::js_class;
use kedo_std::{
    BoundedBufferChannel, BoundedBufferChannelReader, BufferChannel, BufferChannelReader,
    BufferChannelWriter, StreamError, UnboundedBufferChannel,
    UnboundedBufferChannelReader,
};
use kedo_utils::{
    downcast_ref, downcast_ref_mut, js_error, js_error_typ, js_undefined,
    uint8_array_from_bytes, InFlightPrivateData,
};
use rust_jsc::{
    callback, constructor, CallbackContext, ConstructorObject, JSContext, JSError,
    JSFunction, JSObject, JSResult, JSTypedArray, JSValue, ProtectedObject,
};

/// JavaScript-visible bounded byte stream resource.
///
/// The private data is a `BoundedBufferChannel<Vec<u8>>`. Reads that cross an
/// async boundary must move the reader through `InFlightPrivateData` so the JS
/// object remains protected and the reader is restored before JavaScript
/// observes completion.
#[js_class(
    resource = BoundedBufferChannel<Vec<u8>>,
    proto = "ReadableStreamResourcePrototype",
    constructor = stream_reource_constructor,
)]
pub struct ReadableStreamResource {}

#[constructor]
fn stream_reource_constructor(
    ctx: CallbackContext,
    constructor: ConstructorObject,
    high_water_mark: Option<f64>,
) -> JSResult<JSObject> {
    let high_water_mark = high_water_mark.unwrap_or(64.0);

    let state = try_state(&ctx)?;
    let class = match state.classes().get::<ReadableStreamResource>() {
        Some(class) => class,
        None => {
            return Err(JSError::new_typ(
                &ctx,
                "ReadableStreamResource class not found",
            )?)
        }
    };

    let stream = BoundedBufferChannel::new(high_water_mark as usize);
    let object = class.object::<BoundedBufferChannel<Vec<u8>>>(&ctx, Some(stream));

    object.set_prototype(constructor.as_object());
    Ok(object)
}

/// JavaScript-visible reader for a bounded byte stream resource.
///
/// The reader is single-owner private data. Async read operations temporarily
/// take it from the JS object and restore it through `InFlightPrivateData`.
#[js_class(
    resource = BoundedBufferChannelReader<Vec<u8>>,
)]
pub struct ReadableStreamResourceReader {}

/// JavaScript-visible unbounded byte stream resource.
///
/// This prototype is used for internal streams where backpressure is not yet
/// enforced by the channel. Keep new hot paths on bounded channels unless the
/// unbounded policy is documented.
#[js_class(
    resource = UnboundedBufferChannel<Vec<u8>>,
    proto = "UnboundedStreamResourcePrototype",
    constructor = unbounded_stream_resource_constructor,
)]
pub struct UnboundedReadableStreamResource {}

#[constructor]
fn unbounded_stream_resource_constructor(
    ctx: CallbackContext,
    constructor: ConstructorObject,
) -> JSResult<JSObject> {
    let state = try_state(&ctx)?;
    let class = match state.classes().get::<UnboundedReadableStreamResource>() {
        Some(class) => class,
        None => {
            return Err(JSError::new_typ(
                &ctx,
                "UnboundedReadableStreamResource class not found",
            )?)
        }
    };

    let stream = UnboundedBufferChannel::new();
    let object = class.object::<UnboundedBufferChannel<Vec<u8>>>(&ctx, Some(stream));

    object.set_prototype(constructor.as_object());
    Ok(object)
}

/// JavaScript-visible reader for an unbounded byte stream resource.
///
/// Async read operations temporarily own the reader through
/// `InFlightPrivateData` and must restore it before invoking JS callbacks.
#[js_class(
    resource = UnboundedBufferChannelReader<Vec<u8>>,
)]
pub struct UnboundedReadableStreamResourceReader {}

fn bytes_to_js_value(ctx: &JSContext, bytes: Vec<u8>) -> JSResult<JSValue> {
    let chunk = uint8_array_from_bytes(ctx, bytes)?.into();
    Ok(chunk)
}

/// read macro
macro_rules! channel_op_read {
    ($name:ident, $stream:ident) => {
        #[callback]
        fn $name(
            ctx: CallbackContext,
            reader: JSObject,
            callback: JSFunction,
        ) -> JSResult<()> {
            let callback = ProtectedObject::new(callback.into());
            let mut stream_reader: InFlightPrivateData<$stream<Vec<u8>>> =
                match InFlightPrivateData::take(reader) {
                    Ok(stream) => stream,
                    Err(error) => {
                        return Err(js_error_typ!(
                            &ctx,
                            format!("[Op:Read] Invalid reader: {error}")
                        ))
                    }
                };

            let state = try_state(&ctx)?;
            enqueue_job!(state, async move {
                let Some(stream_reader_inner) = stream_reader.data_mut() else {
                    return native_job!(stringify!($name), move |ctx| {
                        Err(js_error_typ!(&ctx, "[Op:Read] Reader state missing"))
                    });
                };
                let result = stream_reader_inner.read().await;
                native_job!(stringify!($name), move |ctx| {
                    if let Err(error) = stream_reader.restore() {
                        return Err(js_error_typ!(
                            &ctx,
                            format!("[Op:Read] Failed to restore reader state: {error}")
                        ));
                    }

                    match result {
                        Ok(bytes) => {
                            let chunk = bytes_to_js_value(&ctx, bytes)?;
                            callback.call(None, &[js_undefined!(&ctx), chunk])?;
                        }
                        Err(err) => match err {
                            StreamError::Closed => {
                                callback.call(
                                    None,
                                    &[
                                        js_undefined!(&ctx),
                                        JSValue::number(&ctx, err.into()),
                                    ],
                                )?;
                            }
                            StreamError::Empty => {
                                callback.call(
                                    None,
                                    &[
                                        js_undefined!(&ctx),
                                        JSValue::number(&ctx, err.into()),
                                    ],
                                )?;
                            }
                            _ => {
                                let error = js_error!(ctx, format!("{}", err));
                                callback.call(None, &[error.into()])?;
                            }
                        },
                    }

                    Ok(())
                })
            });

            Ok(())
        }
    };
}

macro_rules! channel_op_read_sync {
    ($name:ident, $stream:ident) => {
        #[callback]
        fn $name(ctx: CallbackContext, reader: JSObject) -> JSResult<JSValue> {
            let mut readable_stream = match downcast_ref_mut::<$stream<Vec<u8>>>(&reader)
            {
                Some(stream) => stream,
                None => {
                    return Err(js_error_typ!(
                        &ctx,
                        "[Op][ReadSync] Invalid stream reader"
                    ))
                }
            };

            match readable_stream.try_read() {
                Ok(bytes) => {
                    let chunk = bytes_to_js_value(&ctx, bytes)?;
                    Ok(chunk)
                }
                Err(err) => match err {
                    StreamError::Closed => Ok(JSValue::number(&ctx, err.into())),
                    StreamError::Empty => Ok(JSValue::number(&ctx, err.into())),
                    _ => Err(js_error!(&ctx, format!("{}", err))),
                },
            }
        }
    };
}

macro_rules! channel_op_write {
    ($name:ident, $stream:ident) => {
        #[callback]
        fn $name(
            ctx: CallbackContext,
            resource: JSObject,
            chunk: JSTypedArray,
            callback: JSFunction,
        ) -> JSResult<()> {
            let callback = ProtectedObject::new(callback.into());
            let mut channel = match downcast_ref_mut::<$stream<Vec<u8>>>(&resource) {
                Some(stream) => stream,
                None => {
                    return Err(js_error_typ!(&ctx, "[Op:Write]Invalid stream resource"))
                }
            };

            let stream_writer = channel.acquire_writer();
            let stream_writer = match stream_writer {
                Some(writer) => writer,
                None => {
                    return Err(js_error_typ!(&ctx, "[Op:Write] Channel already close"))
                }
            };

            let bytes = chunk.as_vec::<u8>()?;
            let len = bytes.len() as f64;

            let state = try_state(&ctx)?;
            enqueue_job!(state, async move {
                let result = stream_writer.write(bytes).await;
                native_job!(stringify!($name), move |ctx| {
                    match result {
                        Ok(_) => {
                            callback.call(
                                None,
                                &[js_undefined!(&ctx), JSValue::number(&ctx, len)],
                            )?;
                        }
                        Err(err) => match err {
                            StreamError::Closed => {
                                callback.call(
                                    None,
                                    &[
                                        js_undefined!(&ctx),
                                        JSValue::number(&ctx, -1 as f64),
                                    ],
                                )?;
                            }
                            _ => {
                                let error = js_error!(&ctx, format!("{}", err));
                                callback.call(None, &[error.into()])?;
                            }
                        },
                    }
                    Ok(())
                })
            });

            Ok(())
        }
    };
}

macro_rules! channel_op_write_sync {
    ($name:ident, $stream:ident) => {
        #[callback]
        fn $name(
            ctx: CallbackContext,
            resource: JSObject,
            chunk: JSTypedArray,
        ) -> JSResult<f64> {
            let channel = match downcast_ref::<$stream<Vec<u8>>>(&resource) {
                Some(stream) => stream,
                None => return Err(js_error_typ!(&ctx, "[Op:WriteSync] Invalid stream")),
            };

            let bytes = chunk.as_vec::<u8>()?;
            let len = bytes.len() as f64;

            let writer = match channel.writer() {
                Some(writer) => writer,
                None => {
                    return Err(js_error_typ!(
                        &ctx,
                        "[Op:WriteSync] Writer is not available"
                    ))
                }
            };

            match writer.try_write(bytes) {
                Ok(_) => Ok(len),
                Err(e) => {
                    // if stream is closed return -1 otherwise return -2 if the buffer is full
                    match e {
                        StreamError::Closed => Ok(-1.0),
                        StreamError::ChannelFull => Ok(-2.0),
                        _ => Err(js_error_typ!(&ctx, format!("{}", e))),
                    }
                }
            }
        }
    };
}

macro_rules! channel_op_wait_close {
    ($name:ident, $stream:ident) => {
        #[callback]
        fn $name(
            ctx: CallbackContext,
            resource: JSObject,
            should_block: bool,
            callback: JSFunction,
        ) -> JSResult<()> {
            let callback = ProtectedObject::new(callback.into());
            let stream_resource = downcast_ref::<$stream<Vec<u8>>>(&resource);
            let stream_resource = match stream_resource {
                Some(stream) => stream,
                None => return Err(js_error_typ!(&ctx, "[Op:WaitClose] Invalid stream")),
            };

            let completion = stream_resource.completion();
            let future = async move {
                let result = completion.await;
                native_job!(stringify!($name), move |ctx| {
                    match result {
                        Ok(_) => {
                            callback.call(None, &[])?;
                        }
                        Err(err) => {
                            let err_value = js_error!(ctx, format!("{}", err));
                            callback.call(None, &[err_value.into()])?;
                        }
                    }
                    Ok(())
                })
            };

            let state = try_state(&ctx)?;
            let queue = state.job_queue().borrow();
            match should_block {
                true => queue.spawn(Box::pin(future)),
                false => queue.spawn_non_blocking(Box::pin(future)),
            };

            Ok(())
        }
    };
}

macro_rules! channel_op_close {
    ($name:ident, $stream:ident) => {
        #[callback]
        fn $name(resource: JSObject) -> JSResult<()> {
            let mut channel = match downcast_ref_mut::<$stream<Vec<u8>>>(&resource) {
                Some(stream) => stream,
                None => return Ok(()),
            };

            channel.close();
            Ok(())
        }
    };
}

macro_rules! channel_op_acquire_reader {
    ($name:ident, $stream:ident, $class_name:ident, $reader:ident) => {
        #[callback]
        fn $name(ctx: CallbackContext, resource: JSObject) -> JSResult<JSObject> {
            let mut channel = match downcast_ref_mut::<$stream<Vec<u8>>>(&resource) {
                Some(channel) => channel,
                None => {
                    return Err(js_error_typ!(
                        &ctx,
                        "[Op][Acquire] Invalid stream resource"
                    ))
                }
            };

            let reader = match channel.acquire_reader() {
                Some(reader) => reader,
                None => {
                    return Err(js_error_typ!(&ctx, "[Op][Acquire] Reader already taken"))
                }
            };

            let state = try_state(&ctx)?;
            let class = match state.classes().get::<$class_name>() {
                Some(class) => class,
                None => {
                    return Err(js_error_typ!(
                        &ctx,
                        format!("{} class not found", stringify!($class_name))
                    ))
                }
            };

            let stream_reader = class.object::<$reader<Vec<u8>>>(&ctx, Some(reader));

            Ok(stream_reader)
        }
    };
}

// | --------------------- Unbounded Stream Resource API --------------------- |
// |                                                                           |
// | 1. op_close_unbounded_stream                                              |
// | 2. op_acquire_unbounded_stream_reader                                     |
// | 3. op_read_unbounded_stream                                               |
// | 4. op_read_sync_unbounded_stream                                          |
// | 5. op_write_unbounded_stream                                              |
// | 6. op_write_sync_unbounded_stream                                         |
// | 7. op_wait_close_unbounded_stream                                         |
// |                                                                           |
// | ------------------------------------------------------------------------- |
channel_op_read!(op_read_unbounded_stream, UnboundedBufferChannelReader);
channel_op_read_sync!(op_read_sync_unbounded_stream, UnboundedBufferChannelReader);
channel_op_write!(op_write_unbounded_stream, UnboundedBufferChannel);
channel_op_write_sync!(op_write_sync_unbounded_stream, UnboundedBufferChannel);
channel_op_close!(op_close_unbounded_stream, UnboundedBufferChannel);
channel_op_wait_close!(op_wait_close_unbounded_stream, UnboundedBufferChannel);
channel_op_acquire_reader!(
    op_acquire_unbounded_stream_reader,
    UnboundedBufferChannel,
    UnboundedReadableStreamResourceReader,
    UnboundedBufferChannelReader
);

// | ---------------------- Stream Resource API ---------------------- |
// |                                                                   |
// | 1. op_close_stream_resource                                       |
// | 2. op_acquire_stream_reader                                       |
// | 3. op_read_readable_stream                                        |
// | 4. op_read_sync_readable_stream                                   |
// | 5. op_write_readable_stream                                       |
// | 6. op_write_sync_readable_stream                                  |
// | 7. op_wait_close_readable_stream                                  |
// |                                                                   |
// | ------------------------------------------------------------------|
channel_op_read!(op_read_readable_stream, BoundedBufferChannelReader);
channel_op_read_sync!(op_read_sync_readable_stream, BoundedBufferChannelReader);
channel_op_write!(op_write_readable_stream, BoundedBufferChannel);
channel_op_write_sync!(op_write_sync_readable_stream, BoundedBufferChannel);
channel_op_close!(op_close_stream_resource, BoundedBufferChannel);
channel_op_wait_close!(op_wait_close_readable_stream, BoundedBufferChannel);
channel_op_acquire_reader!(
    op_acquire_stream_reader,
    BoundedBufferChannel,
    ReadableStreamResourceReader,
    BoundedBufferChannelReader
);

/// | --------------------- Stream Resource Module ---------------------- |
/// | This module provides utilities for working with stream resources.   |
/// | 1. StreamResourceModule                                             |
/// | 2. ReadableStreamResource                                           |
/// | 3. ReadableStreamResourceReader                                     |
/// | 4. UnboundedReadableStreamResource                                  |
/// |                                                                     |
/// | ------------------------------------------------------------------- |
pub struct StreamResourceModule {}

define_exports!(
    StreamResourceModule,
    @template[ReadableStreamResource, UnboundedReadableStreamResource],
    @function[
        op_read_readable_stream,
        op_read_sync_readable_stream,
        op_write_readable_stream,
        op_write_sync_readable_stream,
        op_close_stream_resource,
        op_wait_close_readable_stream,
        op_acquire_stream_reader,

        op_read_unbounded_stream,
        op_read_sync_unbounded_stream,
        op_write_unbounded_stream,
        op_write_sync_unbounded_stream,
        op_close_unbounded_stream,
        op_wait_close_unbounded_stream,
        op_acquire_unbounded_stream_reader,
    ]
);
