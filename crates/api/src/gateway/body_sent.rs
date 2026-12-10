//! A request body that reports when it has been sent in full, so the wait for
//! the app's response headers starts after a long upload, not during it.

use std::pin::Pin;
use std::task::{Context, Poll};

use axum::body::Body;
use hyper::body::{Body as HttpBody, Bytes, Frame, SizeHint};
use tokio::sync::oneshot;

/// Wraps `body`; the receiver resolves once the body ended or failed (or was
/// dropped unsent). Size and end-of-stream pass through unchanged.
pub(super) fn watch(body: Body) -> (Body, oneshot::Receiver<()>) {
    let (tx, rx) = oneshot::channel();
    let done = if body.is_end_stream() {
        let _ = tx.send(());
        None
    } else {
        Some(tx)
    };
    (Body::new(BodySent { inner: body, done }), rx)
}

struct BodySent {
    inner: Body,
    done: Option<oneshot::Sender<()>>,
}

impl HttpBody for BodySent {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, axum::Error>>> {
        let polled = Pin::new(&mut self.inner).poll_frame(cx);
        let finished = match &polled {
            Poll::Ready(None | Some(Err(_))) => true,
            Poll::Ready(Some(Ok(_))) => self.inner.is_end_stream(),
            Poll::Pending => false,
        };
        if finished && let Some(done) = self.done.take() {
            let _ = done.send(());
        }
        polled
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use futures_util::stream;
    use http_body_util::BodyExt;

    use super::*;

    #[tokio::test]
    async fn signals_once_the_last_chunk_was_read() {
        let chunks = stream::iter(["a", "b"].map(|c| Ok::<_, std::io::Error>(Bytes::from(c))));
        let (body, mut sent) = watch(Body::from_stream(chunks));
        assert!(sent.try_recv().is_err());
        assert_eq!(body.collect().await.unwrap().to_bytes(), "ab");
        assert!(sent.await.is_ok());
    }

    #[tokio::test]
    async fn an_empty_body_counts_as_sent_at_once() {
        let (body, sent) = watch(Body::empty());
        assert!(sent.await.is_ok());
        assert_eq!(body.size_hint().exact(), Some(0));
        let (body, _sent) = watch(Body::from("12345"));
        assert_eq!(body.size_hint().exact(), Some(5));
    }
}
