#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::Arc;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use lar_api::media::{self, MediaState};
use lar_application::media::{GetAcceleration, GetVideoInfo, StreamVideo};
use lar_domain::DomainError;
use lar_domain::files::{ByteStream, RelativePath};
use lar_domain::media::{Acceleration, VideoDecoder, VideoEncoder, VideoTranscoder};
use tower::ServiceExt;

struct Fake;

#[async_trait]
impl VideoTranscoder for Fake {
    async fn acceleration(&self) -> Acceleration {
        Acceleration {
            decoder: VideoDecoder::Drm,
            encoder: VideoEncoder::Software,
        }
    }
    async fn duration(&self, path: &RelativePath) -> Result<Option<f64>, DomainError> {
        if path.as_str().starts_with("missing") {
            return Err(DomainError::NotFound(path.to_string()));
        }
        Ok(Some(61.5))
    }
    async fn stream(&self, path: &RelativePath, start: u32) -> Result<ByteStream, DomainError> {
        let text = format!("{path}@{start}");
        Ok(ByteStream::new(futures_util::stream::iter([Ok(text.into())])))
    }
}

async fn get(uri: &str) -> (StatusCode, String, String) {
    let transcoder = Arc::new(Fake);
    let state = MediaState {
        acceleration: GetAcceleration::new(transcoder.clone()),
        video_info: GetVideoInfo::new(transcoder.clone()),
        stream_video: StreamVideo::new(transcoder),
    };
    let app = axum::Router::new().nest("/api/v1/media", media::routes(state));
    let res = app
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let mime = res
        .headers()
        .get(header::CONTENT_TYPE)
        .map_or(String::new(), |v| v.to_str().unwrap().to_owned());
    let body = res.into_body().collect().await.unwrap().to_bytes();
    (status, mime, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test]
async fn video_info_has_length_and_acceleration() {
    let (status, _, body) = get("/api/v1/media/video?path=Movies/a.mkv").await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["durationSeconds"], 61.5);
    assert_eq!(json["acceleration"]["decoder"], "drm");
    assert_eq!(json["acceleration"]["hardwareDecode"], true);
    assert_eq!(json["acceleration"]["encoder"], "software");
    assert_eq!(json["acceleration"]["hardwareEncode"], false);
}

#[tokio::test]
async fn acceleration_says_what_conversions_run_on() {
    let (status, _, body) = get("/api/v1/media/acceleration").await;
    assert_eq!(status, StatusCode::OK);
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json["decoder"], "drm");
    assert_eq!(json["hardwareEncode"], false);
}

#[tokio::test]
async fn video_info_refuses_bad_paths_and_non_videos() {
    assert_eq!(
        get("/api/v1/media/video?path=notes.txt").await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        get("/api/v1/media/video?path=../x.mp4").await.0,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        get("/api/v1/media/video?path=missing.mp4").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn stream_is_mp4_from_the_start_offset() {
    let (status, mime, body) = get("/api/v1/media/video/stream?path=a.avi&start=30").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(mime, "video/mp4");
    assert_eq!(body, "a.avi@30");
    let (_, _, body) = get("/api/v1/media/video/stream?path=a.avi").await;
    assert_eq!(body, "a.avi@0");
    assert_eq!(
        get("/api/v1/media/video/stream?path=a.avi&start=-1").await.0,
        StatusCode::BAD_REQUEST
    );
}
