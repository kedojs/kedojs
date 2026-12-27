use crate::http::errors::FetchError;
use crate::UnboundedBufferChannelReader;
use bytes::Bytes;
use futures::Stream;
use http_body_util::combinators::BoxBody;
use hyper::body::{Body, Incoming};
use std::pin::Pin;

/// Stream wrapper around Hyper's incoming HTTP body.
///
/// This type yields non-empty data frames as `Bytes` and converts Hyper body
/// errors into `FetchError`. It owns the Hyper `Incoming` body and is polled by
/// the async HTTP/fetch machinery, not from JavaScript directly.
#[derive(Debug)]
pub struct IncomingBodyStream(Incoming);

impl Stream for IncomingBodyStream {
    type Item = Result<Bytes, FetchError>;

    fn poll_next(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        let this = std::pin::Pin::into_inner(self);

        loop {
            break match Pin::new(&mut this.0).poll_frame(cx) {
                std::task::Poll::Ready(Some(Ok(chunk))) => {
                    if let Ok(data) = chunk.into_data() {
                        if !data.is_empty() {
                            break std::task::Poll::Ready(Some(Ok(data)));
                        }
                    }

                    continue;
                }
                std::task::Poll::Ready(Some(Err(e))) => {
                    std::task::Poll::Ready(Some(Err(FetchError::from(e))))
                }
                std::task::Poll::Ready(None) => std::task::Poll::Ready(None),
                std::task::Poll::Pending => std::task::Poll::Pending,
            };
        }
    }
}

impl IncomingBodyStream {
    /// Wrap a Hyper incoming body stream.
    pub fn new(incoming: Incoming) -> Self {
        IncomingBodyStream(incoming)
    }
}

/// Stream wrapper for internally produced request or response body chunks.
///
/// Chunks come from an unbounded KedoJS buffer-channel reader. Empty chunks are
/// skipped, non-empty chunks are converted to `Bytes`, and channel closure ends
/// the stream.
#[derive(Debug)]
pub struct InternalBodyStream(UnboundedBufferChannelReader<Vec<u8>>);

impl Stream for InternalBodyStream {
    type Item = Result<Bytes, FetchError>;

    fn poll_next(
        self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Self::Item>> {
        let this = std::pin::Pin::into_inner(self);

        loop {
            break match Pin::new(&mut this.0).poll_next(cx) {
                std::task::Poll::Ready(Some(chunk)) => {
                    if !chunk.is_empty() {
                        let data = Bytes::from(chunk);
                        break std::task::Poll::Ready(Some(Ok(data)));
                    }

                    continue;
                }
                std::task::Poll::Ready(None) => std::task::Poll::Ready(None),
                std::task::Poll::Pending => std::task::Poll::Pending,
            };
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.0.size_hint()
    }
}

impl InternalBodyStream {
    /// Wrap an internal byte-channel reader as a body stream.
    pub fn new(stream: UnboundedBufferChannelReader<Vec<u8>>) -> Self {
        InternalBodyStream(stream)
    }
}

impl Body for InternalBodyStream {
    type Data = bytes::Bytes;
    type Error = FetchError;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<hyper::body::Frame<Self::Data>, Self::Error>>>
    {
        let this = std::pin::Pin::into_inner(self);

        loop {
            break match Pin::new(&mut this.0).poll_next(cx) {
                std::task::Poll::Ready(Some(chunk)) => {
                    if !chunk.is_empty() {
                        let data = Bytes::from(chunk);
                        break std::task::Poll::Ready(Some(Ok(
                            hyper::body::Frame::data(data),
                        )));
                    }

                    continue;
                }
                std::task::Poll::Ready(None) => std::task::Poll::Ready(None),
                std::task::Poll::Pending => std::task::Poll::Pending,
            };
        }
    }
}

/// Boxed HTTP body type used by KedoJS fetch and server code.
pub type HttpBody = BoxBody<bytes::Bytes, FetchError>;
