use std::sync::Arc;

use super::*;

const HOUR: Duration = Duration::from_secs(3600);

fn draft(max: Option<u32>, expires_at: Option<SystemTime>) -> ShareLinkDraft {
    ShareLinkDraft {
        path: RelativePath::parse("Photos/a.jpg").unwrap(),
        is_folder: false,
        created_at: time_of(1_000_000),
        expires_at,
        password: Some(PasswordHash("$argon2id$x".into())),
        max_downloads: max,
    }
}

#[tokio::test]
async fn create_find_list_delete() {
    let pool = crate::db::memory().await.unwrap();
    let repo = SqliteShareLinkRepository::new(pool.clone());
    let token = ShareToken::from_bytes([1; 32]);
    let link = repo.create(&token, &draft(Some(3), None)).await.unwrap();
    assert_eq!(link.path.as_str(), "Photos/a.jpg");
    assert_eq!(link.password, Some(PasswordHash("$argon2id$x".into())));
    assert_eq!(repo.find_by_token(&token).await.unwrap(), Some(link.clone()));
    assert_eq!(
        repo.find_by_token(&ShareToken::from_bytes([2; 32]))
            .await
            .unwrap(),
        None
    );
    repo.create(&ShareToken::from_bytes([3; 32]), &draft(None, None))
        .await
        .unwrap();
    let ids: Vec<_> = repo.list().await.unwrap().iter().map(|l| l.id).collect();
    assert_eq!(ids, [link.id + 1, link.id]);

    let stored: Vec<u8> = sqlx::query_scalar("SELECT token_hash FROM share_links_links WHERE id = ?")
        .bind(link.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stored, hash(&token));
    assert_ne!(stored, token.as_bytes().to_vec());

    repo.delete(link.id).await.unwrap();
    assert_eq!(repo.find_by_token(&token).await.unwrap(), None);
    assert!(matches!(
        repo.delete(link.id).await,
        Err(DomainError::NotFound(_))
    ));
}

#[tokio::test]
async fn counting_respects_limit_and_expiry() {
    let repo = SqliteShareLinkRepository::new(crate::db::memory().await.unwrap());
    let now = time_of(1_000_000);
    let link = repo
        .create(
            &ShareToken::from_bytes([1; 32]),
            &draft(Some(1), Some(now + HOUR)),
        )
        .await
        .unwrap();
    assert!(repo.count_download(link.id, now).await.unwrap());
    assert!(!repo.count_download(link.id, now).await.unwrap());
    let open = repo
        .create(&ShareToken::from_bytes([2; 32]), &draft(None, Some(now + HOUR)))
        .await
        .unwrap();
    assert!(repo.count_download(open.id, now).await.unwrap());
    assert!(!repo.count_download(open.id, now + HOUR).await.unwrap());
}

#[tokio::test]
async fn parallel_downloads_never_pass_the_limit() {
    let tmp = tempfile::tempdir().unwrap();
    let pool = crate::db::open(&tmp.path().join("lar.db")).await.unwrap();
    let repo = Arc::new(SqliteShareLinkRepository::new(pool));
    let link = repo
        .create(&ShareToken::from_bytes([1; 32]), &draft(Some(5), None))
        .await
        .unwrap();
    let now = time_of(1_000_000);
    let tries: Vec<_> = (0..40)
        .map(|_| {
            let repo = repo.clone();
            tokio::spawn(async move { repo.count_download(link.id, now).await.unwrap() })
        })
        .collect();
    let mut counted = 0;
    for t in tries {
        counted += usize::from(t.await.unwrap());
    }
    assert_eq!(counted, 5);
    let stored = repo
        .find_by_token(&ShareToken::from_bytes([1; 32]))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.downloads, 5);
}

#[tokio::test]
async fn grants_are_per_link_expire_and_go_with_the_link() {
    let repo = SqliteShareLinkRepository::new(crate::db::memory().await.unwrap());
    let now = time_of(1_000_000);
    let a = repo
        .create(&ShareToken::from_bytes([1; 32]), &draft(None, None))
        .await
        .unwrap();
    let b = repo
        .create(&ShareToken::from_bytes([2; 32]), &draft(None, None))
        .await
        .unwrap();
    let grant = ShareToken::from_bytes([9; 32]);
    repo.add_grant(a.id, &grant, now, now + HOUR).await.unwrap();
    assert!(repo.has_grant(a.id, &grant, now).await.unwrap());
    assert!(!repo.has_grant(b.id, &grant, now).await.unwrap());
    assert!(!repo.has_grant(a.id, &grant, now + HOUR).await.unwrap());
    repo.delete(a.id).await.unwrap();
    assert!(!repo.has_grant(a.id, &grant, now).await.unwrap());
}
