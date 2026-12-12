//! Draft previews are side-effect free. Saved rules are scoped to one folder.

use super::*;
use lar_domain::files::{UploadTagRules, UploadTagStore};
use serde_json::json;

#[async_trait]
impl UploadTagStore for Fake {
    async fn rules(&self, dir: &RelativePath) -> Result<UploadTagRules, DomainError> {
        assert_eq!(dir.as_str(), "Docs");
        UploadTagRules::parse([("pdf", "blue")])
    }

    async fn replace_rules(&self, dir: &RelativePath, rules: &UploadTagRules) -> Result<(), DomainError> {
        assert_eq!(dir.as_str(), "Docs");
        assert_eq!(rules.entries(), &[("pdf".to_string(), TagColor::Blue)]);
        Ok(())
    }
}

#[tokio::test]
async fn upload_tags_validate_directory_rules_and_preview_without_mutation() {
    let url = "/api/v1/files/upload-tags?path=Docs";
    let draft = json!([{"extension":"pdf","color":"blue"}]);
    assert_eq!(get(url).await.json(), draft);
    assert_eq!(put_json(url, draft.clone()).await.status, StatusCode::NO_CONTENT);
    let preview = "/api/v1/files/upload-tags/preview?name=bill.PDF";
    let sample = post_json(preview, json!([{"extension":"pdf","color":"red"}])).await;
    assert_eq!(sample.status, StatusCode::OK);
    assert_eq!(sample.json(), "red");
    assert_eq!(get(url).await.json(), draft);
    assert_eq!(
        put_json(url, json!([{"extension":"*","color":"blue"}]))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        put_json(&format!("{url}&space=2"), draft.clone()).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        put_json("/api/v1/files/upload-tags?path=..", draft).await.status,
        StatusCode::BAD_REQUEST
    );
}
