//! The converted video as a byte stream that owns its `ffmpeg` process.

use std::pin::Pin;
use std::task::{Context, Poll};

use bytes::Bytes;
use futures_util::Stream;
use tokio::process::{Child, ChildStdout};
use tokio::sync::OwnedSemaphorePermit;
use tokio_util::io::ReaderStream;

/// `ffmpeg`'s output. Dropping it (the browser closed the request, for example to seek) kills
/// the process and frees its conversion slot.
pub(super) struct ConversionStream {
    output: ReaderStream<ChildStdout>,
    // Held only for their drop: `kill_on_drop` stops ffmpeg, the permit frees the slot.
    _child: Child,
    _permit: OwnedSemaphorePermit,
}

impl ConversionStream {
    pub(super) fn new(output: ChildStdout, child: Child, permit: OwnedSemaphorePermit) -> Self {
        Self {
            output: ReaderStream::with_capacity(output, 64 * 1024),
            _child: child,
            _permit: permit,
        }
    }
}

impl Stream for ConversionStream {
    type Item = std::io::Result<Bytes>;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Self::Item>> {
        Pin::new(&mut self.output).poll_next(cx)
    }
}
