//! Pruebas de page repo (CRUD, slug global unique).
//! T1.13 de `openspec/changes/series-episodes-refactor/tasks.md`.

use skribo::content::repos::{
    create_page, delete_page, get_by_id_page, get_by_slug_page, list_page, publish_page,
    update_page, NewPage,
};
use skribo::models::page::PageStatus;
use sqlx::SqlitePool;
use tempfile::TempDir;

async fn test_pool() -> (SqlitePool, TempDir) {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&db_path)
                .create_if_missing(true)
                .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    // Clean seeded data so tests start from a known state
    sqlx::query("DELETE FROM pages")
        .execute(&pool)
        .await
        .unwrap();
    (pool, dir)
}

fn new_page(slug: &str, title: &str) -> NewPage {
    NewPage {
        slug: slug.to_string(),
        title: title.to_string(),
        content_md: "# Test".to_string(),
        content_html: "<p>Test</p>".to_string(),
        seo_title: None,
        seo_description: None,
        seo_json_ld: None,
        status: PageStatus::Draft,
        template: "page.html.j2".to_string(),
    }
}

#[tokio::test]
async fn page_repo_create_and_get() {
    let (pool, _dir) = test_pool().await;
    let p = new_page("about", "About");
    let created = create_page(&pool, &p).await.unwrap();
    assert_eq!(created.slug, "about");
    assert_eq!(created.title, "About");
    assert_eq!(created.status, PageStatus::Draft);

    let got = get_by_id_page(&pool, &created.id.to_string())
        .await
        .unwrap();
    assert_eq!(got.title, "About");

    let by_slug = get_by_slug_page(&pool, "about").await.unwrap();
    assert_eq!(by_slug.id, created.id);
}

#[tokio::test]
async fn page_repo_list() {
    let (pool, _dir) = test_pool().await;
    create_page(&pool, &new_page("a", "A")).await.unwrap();
    create_page(&pool, &new_page("b", "B")).await.unwrap();

    let all = list_page(&pool, None).await.unwrap();
    assert_eq!(all.len(), 2);

    let drafts = list_page(&pool, Some(PageStatus::Draft)).await.unwrap();
    assert_eq!(drafts.len(), 2);
}

#[tokio::test]
async fn page_repo_update() {
    let (pool, _dir) = test_pool().await;
    let created = create_page(&pool, &new_page("orig", "Original"))
        .await
        .unwrap();

    let mut updated = new_page("orig-updated", "Updated Title");
    updated.status = PageStatus::Published;
    let res = update_page(&pool, &created.id.to_string(), &updated)
        .await
        .unwrap();
    assert_eq!(res.slug, "orig-updated");
    assert_eq!(res.title, "Updated Title");
    assert_eq!(res.status, PageStatus::Published);
}

#[tokio::test]
async fn page_repo_delete() {
    let (pool, _dir) = test_pool().await;
    let created = create_page(&pool, &new_page("to-delete", "Delete me"))
        .await
        .unwrap();
    delete_page(&pool, &created.id.to_string()).await.unwrap();
    let err = get_by_id_page(&pool, &created.id.to_string()).await;
    assert!(err.is_err());
}

#[tokio::test]
async fn page_repo_slug_is_globally_unique() {
    let (pool, _dir) = test_pool().await;
    create_page(&pool, &new_page("contacto", "Contacto"))
        .await
        .unwrap();
    let dup = create_page(&pool, &new_page("contacto", "Contacto 2")).await;
    assert!(dup.is_err());
    let err = dup.unwrap_err();
    match err {
        skribo::error::AppError::Conflict(_) => {}
        other => panic!("expected Conflict, got: {other:?}"),
    }
}

#[tokio::test]
async fn page_repo_publish() {
    let (pool, _dir) = test_pool().await;
    let created = create_page(&pool, &new_page("pub-me", "Publish me"))
        .await
        .unwrap();
    assert_eq!(created.status, PageStatus::Draft);
    let published = publish_page(&pool, &created.id.to_string()).await.unwrap();
    assert_eq!(published.status, PageStatus::Published);
}
