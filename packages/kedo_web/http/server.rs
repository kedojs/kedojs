use crate::{
    http::response::FetchResponseExt,
    signals::{InternalSignal, OneshotSignal},
    HttpRequestResource,
};
use futures::future::poll_fn;
use kedo_core::{enqueue_job, native_job, try_state, ClassTable, NativeJob};
use kedo_macros::js_class;
use kedo_std::{
    BufferChannelReader, HttpConfig, HttpRequest, HttpRequestEvent, HttpResponse,
    HttpResponseChannel, HttpServer, HttpServerBuilder, HttpSocketAddr, StreamError,
    UnboundedBufferChannelReader,
};
use kedo_utils::{
    downcast_ref_mut, js_error, js_error_typ, js_undefined, InFlightPrivateData,
    OneShotPrivateData,
};
use rust_jsc::{
    callback, class::ClassError, constructor, CallbackContext, ConstructorObject,
    JSClass, JSClassAttribute, JSContext, JSError, JSFunction, JSObject, JSResult,
    JSValue, ProtectedObject,
};
use std::net::{SocketAddr, ToSocketAddrs};
use tokio_rustls::rustls::pki_types::{pem::PemObject, CertificateDer, PrivateKeyDer};

struct ServerOptions {
    address: SocketAddr,
    tls: Option<ServerTlsOptions>,
}

struct ServerTlsOptions {
    certs: Vec<CertificateDer<'static>>,
    key: PrivateKeyDer<'static>,
}

impl ServerOptions {
    fn from_object(value: &JSObject, ctx: &JSContext) -> JSResult<Self> {
        let port = Self::port_from_object(value, ctx)?;
        let hostname = value.get_property("hostname")?.as_string()?.to_string();
        let tls = Self::tls_from_object(value, ctx)?;

        let mut parsed_hostname = match (hostname.clone(), port).to_socket_addrs() {
            Ok(parsed) => parsed,
            Err(err) => {
                return Err(JSError::new_typ(
                    ctx,
                    format!("Failed to parse hostname: {}", err),
                )?);
            }
        };
        let address = match parsed_hostname.next() {
            Some(addr) => addr,
            None => return Err(JSError::new_typ(ctx, "Failed to parse hostname")?),
        };

        Ok(Self { address, tls })
    }

    fn address(&self) -> SocketAddr {
        self.address
    }

    fn into_tls(self) -> Option<ServerTlsOptions> {
        self.tls
    }

    fn optional_string(value: &JSObject, property: &str) -> JSResult<Option<String>> {
        let property_value = value.get_property(property)?;
        if property_value.is_undefined() || property_value.is_null() {
            return Ok(None);
        }

        Ok(Some(property_value.as_string()?.to_string()))
    }

    fn port_from_object(value: &JSObject, ctx: &JSContext) -> JSResult<u16> {
        let port = value.get_property("port")?.as_number()?;
        if !port.is_finite()
            || port.fract() != 0.0
            || port < 0.0
            || port > u16::MAX as f64
        {
            return Err(JSError::new_typ(
                ctx,
                "Kedo.serve port must be an integer between 0 and 65535",
            )?);
        }

        Ok(port as u16)
    }

    fn tls_from_object(
        value: &JSObject,
        ctx: &JSContext,
    ) -> JSResult<Option<ServerTlsOptions>> {
        let key = Self::optional_string(value, "key")?;
        let cert = Self::optional_string(value, "cert")?;

        let (key, cert) = match (key, cert) {
            (Some(key), Some(cert)) => (key, cert),
            (None, None) => return Ok(None),
            _ => {
                return Err(JSError::new_typ(
                    ctx,
                    "Both TLS key and certificate are required",
                )?)
            }
        };

        let key_format = Self::optional_string(value, "keyFormat")?
            .unwrap_or_else(|| "pem".to_string());
        if key_format != "pem" {
            return Err(JSError::new_typ(
                ctx,
                "Kedo.serve TLS currently supports PEM key/cert strings only",
            )?);
        }

        let certs = match CertificateDer::pem_slice_iter(cert.as_bytes())
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(certs) if !certs.is_empty() => certs,
            Ok(_) => {
                return Err(JSError::new_typ(
                    ctx,
                    "TLS certificate PEM did not contain any certificates",
                )?)
            }
            Err(err) => {
                return Err(JSError::new_typ(
                    ctx,
                    format!("Failed to parse TLS certificate PEM: {}", err),
                )?)
            }
        };

        let key = match PrivateKeyDer::from_pem_slice(key.as_bytes()) {
            Ok(key) => key,
            Err(err) => {
                return Err(JSError::new_typ(
                    ctx,
                    format!("Failed to parse TLS private key PEM: {}", err),
                )?)
            }
        };

        Ok(Some(ServerTlsOptions { certs, key }))
    }
}

fn request_event_to_object(
    ctx: &JSContext,
    mut event: HttpRequestEvent,
) -> JSResult<JSObject> {
    let state = try_state(ctx)?;
    let classes = state.classes();
    let sender = match event.channel.take() {
        Some(sender) => sender,
        None => return Err(js_error_typ!(ctx, "[Op:ReadRequestEvent] Sender missing")),
    };

    let request_class = match classes.get::<HttpRequestResource>() {
        Some(class) => class,
        None => return Err(js_error_typ!(ctx, "HttpRequestResource class not found")),
    };
    let sender_class = match classes.get::<RequestEventResource>() {
        Some(class) => class,
        None => return Err(js_error_typ!(ctx, "RequestEventResource class not found")),
    };
    let request_object =
        request_class.object::<HttpRequest>(ctx, Some(HttpRequest::new(event.req)));
    let sender_object = sender_class.object::<HttpResponseChannel>(ctx, Some(sender));

    let object = JSObject::new(ctx);
    object.set_property("request", &request_object, Default::default())?;
    object.set_property("sender", &sender_object, Default::default())?;
    Ok(object)
}

/// JavaScript-visible reader for pending HTTP request events.
///
/// The private data is an `UnboundedBufferChannelReader<HttpRequestEvent>`.
/// Synchronous reads borrow it directly; async reads take and restore it through
/// `InFlightPrivateData` so the JS object remains protected while the read is
/// pending.
#[js_class(
    resource = UnboundedBufferChannelReader<HttpRequestEvent>,
    proto = "NetworkBufferChannelReaderPrototype",
)]
pub struct NetworkBufferChannelReaderResource {}

#[callback]
fn op_read_request_event(ctx: CallbackContext, reader: JSObject) -> JSResult<JSValue> {
    let event =
        match downcast_ref_mut::<UnboundedBufferChannelReader<HttpRequestEvent>>(&reader)
        {
            Some(mut reader) => reader.try_read(),
            None => {
                return Err(js_error_typ!(
                    &ctx,
                    "[Op:ReadRequestEvent] Invalid resource object"
                ))
            }
        };

    let event = match event {
        Ok(event) => event,
        Err(err) => match err {
            StreamError::Closed | StreamError::Empty => {
                return Ok(JSValue::number(&ctx, err.into()));
            }
            _ => {
                return Err(js_error_typ!(
                    &ctx,
                    format!("[Op:ReadRequestEvent] {}", err)
                ))
            }
        },
    };

    Ok(request_event_to_object(&ctx, event)?.into())
}

#[callback]
fn op_read_async_request_event(
    ctx: CallbackContext,
    reader: JSObject,
    callback: JSFunction,
) -> JSResult<()> {
    let state = try_state(&ctx)?;
    let mut reader_state: InFlightPrivateData<
        UnboundedBufferChannelReader<HttpRequestEvent>,
    > = match InFlightPrivateData::take(reader) {
        Ok(stream_reader) => stream_reader,
        Err(error) => {
            return Err(js_error_typ!(
                &ctx,
                format!("[Op:ReadRequestEvent] Invalid resource object: {error}")
            ))
        }
    };

    let callback = ProtectedObject::new(callback.into());

    enqueue_job!(state, async move {
        let Some(reader_state_inner) = reader_state.data_mut() else {
            return native_job!("op_read_async_request_event", move |ctx| {
                Err(js_error_typ!(
                    &ctx,
                    "[Op:ReadRequestEvent] Resource state missing"
                ))
            });
        };
        let event = reader_state_inner.read().await;

        native_job!("op_read_async_request_event", move |ctx| {
            if let Err(error) = reader_state.restore() {
                return Err(js_error_typ!(
                    &ctx,
                    format!(
                        "[Op:ReadRequestEvent] Failed to restore resource state: {error}"
                    )
                ));
            }

            let event = match event {
                Ok(event) => event,
                Err(err) => match err {
                    StreamError::Closed | StreamError::Empty => {
                        let _ = callback.call(
                            None,
                            &[js_undefined!(&ctx), JSValue::number(ctx, err.into())],
                        )?;
                        return Ok(());
                    }
                    _ => {
                        let _ = callback
                            .call(None, &[js_error!(ctx, format!("{}", err)).into()])?;
                        return Ok(());
                    }
                },
            };

            let object = request_event_to_object(ctx, event)?;
            let _ = callback.call(None, &[js_undefined!(&ctx), object.into()])?;
            Ok(())
        })
    });

    Ok(())
}

async fn handle_server_shutdown(
    server: HttpServer,
    mut signal: Option<OneshotSignal>,
) -> NativeJob {
    let shutdown = server.listen();

    tokio::select! {
        // Handle Ctrl-C signal
        _ = tokio::signal::ctrl_c() => {
            println!("\nReceived Ctrl-C, shutting down server...");
            shutdown.shutdown();
        }
        _ = poll_fn(move |cx| {
            if let Some(sig) = signal.as_mut() {
                sig.poll_signal(cx)
            } else {
                // Never resolves if no signal is provided
                std::task::Poll::Pending
            }
        }) => {
            println!("Received shutdown signal, shutting down server...");
            shutdown.shutdown();
        }
    }

    NativeJob::new(|_| Ok(()))
}

#[callback]
fn op_internal_start_server(
    ctx: CallbackContext,
    options_args: JSObject,
    callback: JSFunction,
) -> JSResult<()> {
    let callback = ProtectedObject::new(callback.into());
    let options = ServerOptions::from_object(&options_args, &ctx)?;
    let signal = options_args.get_property("signal")?;
    let mut internal_signal = None;
    if !signal.is_null() && signal.is_object() {
        let signal = signal.as_object()?;

        internal_signal = match downcast_ref_mut::<InternalSignal>(&signal) {
            Some(mut internal) => internal.get_signal(),
            None => return Err(js_error!(&ctx, "Invalid Signal Object")),
        };
    }

    let address = options.address();
    let mut server_builder = HttpServerBuilder::new(HttpSocketAddr::IpSocket(address))
        .config(HttpConfig::default());
    if let Some(tls) = options.into_tls() {
        server_builder = match server_builder.tls_config(tls.certs, tls.key) {
            Ok(builder) => builder,
            Err(err) => {
                return Err(js_error_typ!(
                    &ctx,
                    format!("Failed to configure TLS: {}", err)
                ))
            }
        };
    }
    let server = server_builder.bind();

    let state = try_state(&ctx)?;
    enqueue_job!(state, async move {
        let server = server.await;

        native_job!("op_internal_start_server", move |ctx| {
            let state = try_state(ctx)?;

            match server {
                Ok((http_server, reader)) => {
                    let reader_class =
                        match state.classes().get::<NetworkBufferChannelReaderResource>()
                        {
                            Some(class) => class,
                            None => {
                                return Err(js_error_typ!(
                                    &ctx,
                                    "NetworkBufferChannelReaderResource class not found"
                                ))
                            }
                        };
                    let reader_object = reader_class.object(ctx, Some(reader));

                    let shutdown_signal =
                        handle_server_shutdown(http_server, internal_signal);
                    state.job_queue().borrow().spawn(Box::pin(shutdown_signal));

                    let address = JSValue::string(ctx, format!("{}", address));
                    let object = JSObject::new(ctx);
                    object.set_property("address", &address, Default::default())?;
                    object.set_property("reader", &reader_object, Default::default())?;
                    callback.call(None, &[js_undefined!(&ctx), object.into()])?;
                }
                Err(err) => {
                    let error = js_error!(ctx, format!("{}", err));
                    callback.call(None, &[error.into()])?;
                }
            };

            Ok(())
        })
    });

    Ok(())
}

/// Installs HTTP-server native operations into a module export object.
///
/// # Errors
///
/// Returns a JavaScriptCore error if any export property cannot be installed.
pub fn server_exports(ctx: &JSContext, exports: &JSObject) -> JSResult<()> {
    let op_internal_start_server_fn = JSFunction::callback(
        ctx,
        Some("op_internal_start_server"),
        Some(op_internal_start_server),
    );

    let op_send_event_response_fn = JSFunction::callback(
        ctx,
        Some("op_send_event_response"),
        Some(op_send_event_response),
    );

    exports.set_property(
        "op_internal_start_server",
        &op_internal_start_server_fn,
        Default::default(),
    )?;

    exports.set_property(
        "op_send_event_response",
        &op_send_event_response_fn,
        Default::default(),
    )?;

    let op_read_request_event_fn = JSFunction::callback(
        ctx,
        Some("op_read_request_event"),
        Some(op_read_request_event),
    );
    exports.set_property(
        "op_read_request_event",
        &op_read_request_event_fn,
        Default::default(),
    )?;
    let op_read_async_request_event_fn = JSFunction::callback(
        ctx,
        Some("op_read_async_request_event"),
        Some(op_read_async_request_event),
    );
    exports.set_property(
        "op_read_async_request_event",
        &op_read_async_request_event_fn,
        Default::default(),
    )?;

    Ok(())
}

/// One-shot JavaScript-visible sender for an HTTP request event response.
///
/// The private data is an `HttpResponseChannel`. `op_send_event_response`
/// consumes it through `OneShotPrivateData`, so a successful send intentionally
/// leaves the JS object spent. A second send must become a JS resource error.
pub struct RequestEventResource {}

impl RequestEventResource {
    pub const CLASS_NAME: &'static str = "RequestEventResource";

    pub fn init_class(manaager: &mut ClassTable) -> Result<(), ClassError> {
        let builder = JSClass::builder(Self::CLASS_NAME);
        let class = builder
            .call_as_constructor(Some(Self::constructor))
            .set_attributes(JSClassAttribute::NoAutomaticPrototype.into())
            .build::<HttpResponseChannel>()?;

        manaager.insert::<Self>(class);
        Ok(())
    }

    #[constructor]
    fn constructor(
        ctx: CallbackContext,
        constructor: ConstructorObject,
    ) -> JSResult<JSObject> {
        let state = try_state(&ctx)?;
        let class = match state.classes().get::<RequestEventResource>() {
            Some(class) => class,
            None => return Err(JSError::new_typ(&ctx, "RequestEvent class not found")?),
        };

        let object = class.object::<HttpResponseChannel>(&ctx, None);
        object.set_prototype(constructor.as_object());
        Ok(object)
    }
}

#[callback]
fn op_send_event_response(
    ctx: CallbackContext,
    sender: JSObject,
    response: JSObject,
) -> JSResult<()> {
    let fetch_response = HttpResponse::from_object(&ctx, &response)?;
    let http_response: hyper::Response<_> = match fetch_response.try_into() {
        Ok(response) => response,
        Err(err) => return Err(JSError::new_typ(&ctx, err.to_string())?),
    };

    let http_sender = match OneShotPrivateData::<HttpResponseChannel>::take(sender) {
        Ok(sender) => sender.into_inner(),
        Err(error) => {
            return Err(js_error_typ!(
                &ctx,
                format!("[Op:SendResponse] Invalid resource object: {error}")
            ))
        }
    };

    let _ = http_sender.send(http_response);
    Ok(())
}
