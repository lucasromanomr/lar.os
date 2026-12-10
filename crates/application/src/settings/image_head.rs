use bytes::{Bytes, BytesMut};
use futures_util::{StreamExt, future, stream};
use lar_domain::files::ByteStream;

/// Reads from `body` until at least `len` bytes are in hand or it ends, and
/// gives back those bytes plus a stream that still yields everything, head
/// included. Holds at most one chunk beyond `len` in memory.
pub(super) async fn read_head(mut body: ByteStream, len: usize) -> std::io::Result<(Bytes, ByteStream)> {
    let mut head = BytesMut::new();
    while head.len() < len {
        match body.next().await {
            Some(chunk) => head.extend_from_slice(&chunk?),
            None => break,
        }
    }
    let head = head.freeze();
    let whole = stream::once(future::ready(Ok(head.clone()))).chain(body);
    Ok((head, ByteStream::new(whole)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunks(parts: &[&'static [u8]]) -> ByteStream {
        ByteStream::new(stream::iter(
            parts
                .iter()
                .map(|p| Ok(Bytes::from_static(p)))
                .collect::<Vec<_>>(),
        ))
    }

    async fn collect(body: ByteStream) -> Vec<u8> {
        body.map(|c| c.unwrap().to_vec()).concat().await
    }

    #[tokio::test]
    async fn gathers_small_chunks_and_keeps_every_byte() {
        let (head, rest) = read_head(chunks(&[b"ab", b"cd", b"ef", b"gh"]), 5).await.unwrap();
        assert_eq!(&head[..], b"abcdef");
        assert_eq!(collect(rest).await, b"abcdefgh");
    }

    #[tokio::test]
    async fn short_or_empty_bodies_end_early() {
        let (head, rest) = read_head(chunks(&[b"ab"]), 12).await.unwrap();
        assert_eq!(&head[..], b"ab");
        assert_eq!(collect(rest).await, b"ab");
        let (head, _) = read_head(chunks(&[]), 12).await.unwrap();
        assert!(head.is_empty());
    }

    #[tokio::test]
    async fn passes_errors_on() {
        let body = ByteStream::new(stream::iter([Err(std::io::Error::other("cut"))]));
        assert!(read_head(body, 4).await.is_err());
    }
}
