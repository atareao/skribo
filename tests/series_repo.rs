//! Pruebas de serie repo (CRUD, list_by_type, find_by_slug).
//! T1.10 de `openspec/changes/series-episodes-refactor/tasks.md`.

use skribo::content::repos::{
    create_series, delete_series, get_by_id_series, get_by_slug_series, list_by_type_series,
    list_series, normalize_series_slug, update_series,
};
use skribo::content::series_repo::NewSeries;
use skribo::models::{SeriesStatus, SeriesType};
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
    // Aplicar migraciones (incluye la de series/episodes)
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    // Clean seeded data so tests start from a known state
    sqlx::query("DELETE FROM episodes")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM series")
        .execute(&pool)
        .await
        .unwrap();
    (pool, dir)
}

#[tokio::test]
async fn series_repo_create_and_get() {
    let (pool, _dir) = test_pool().await;
    let series = NewSeries {
        slug: "blog".to_string(),
        r#type: SeriesType::Post,
        title: "Blog".to_string(),
        description: Some("My blog".to_string()),
        ..Default::default()
    };
    let created = create_series(&pool, &series).await.unwrap();
    assert_eq!(created.title, "Blog");
    assert_eq!(created.slug, "blog");
    assert_eq!(created.r#type, SeriesType::Post);
    assert_eq!(created.status, SeriesStatus::Draft);

    // Get by id
    let got = get_by_id_series(&pool, &created.id.to_string())
        .await
        .unwrap();
    assert_eq!(got.title, "Blog");

    // Get by slug
    let by_slug = get_by_slug_series(&pool, "blog").await.unwrap();
    assert_eq!(by_slug.title, "Blog");
}

#[tokio::test]
async fn series_repo_list_by_type() {
    let (pool, _dir) = test_pool().await;

    // Create a post series
    let series_post = NewSeries {
        slug: "my-blog".to_string(),
        r#type: SeriesType::Post,
        title: "My Blog".to_string(),
        ..Default::default()
    };
    create_series(&pool, &series_post).await.unwrap();

    // Create a podcast series
    let series_podcast = NewSeries {
        slug: "my-podcast".to_string(),
        r#type: SeriesType::Podcast,
        title: "My Podcast".to_string(),
        ..Default::default()
    };
    create_series(&pool, &series_podcast).await.unwrap();

    // List by type = Post
    let (posts, _total) = list_by_type_series(&pool, SeriesType::Post).await.unwrap();
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].title, "My Blog");

    // List by type = Podcast
    let (podcasts, _total) = list_by_type_series(&pool, SeriesType::Podcast)
        .await
        .unwrap();
    assert_eq!(podcasts.len(), 1);
    assert_eq!(podcasts[0].title, "My Podcast");
}

#[tokio::test]
async fn series_repo_list_all() {
    let (pool, _dir) = test_pool().await;

    let s1 = NewSeries {
        slug: "s1".to_string(),
        r#type: SeriesType::Post,
        title: "Series 1".to_string(),
        ..Default::default()
    };
    create_series(&pool, &s1).await.unwrap();

    let s2 = NewSeries {
        slug: "s2".to_string(),
        r#type: SeriesType::Post,
        title: "Series 2".to_string(),
        ..Default::default()
    };
    create_series(&pool, &s2).await.unwrap();

    let (all, _total) = list_series(&pool, None, None, None, None).await.unwrap();
    assert_eq!(all.len(), 2);
}

/// #117: paginación real en SQL (limit/offset) con total real.
#[tokio::test]
async fn series_repo_list_with_pagination() {
    let (pool, _dir) = test_pool().await;

    // 12 posts + 3 podcasts = 15 series.
    for i in 0..12 {
        create_series(
            &pool,
            &NewSeries {
                slug: format!("page-post-{i}"),
                r#type: SeriesType::Post,
                title: format!("Post {i}"),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    }
    for i in 0..3 {
        create_series(
            &pool,
            &NewSeries {
                slug: format!("page-podcast-{i}"),
                r#type: SeriesType::Podcast,
                title: format!("Podcast {i}"),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    }

    // Página 1: limit=10, offset=0 → 10 items, total 15.
    let (items, total) = list_series(&pool, None, None, Some(10), Some(0))
        .await
        .unwrap();
    assert_eq!(items.len(), 10, "página 1 debe devolver 10 items");
    assert_eq!(total, 15, "total debe ser el recuento real (15)");

    // Página 2: limit=10, offset=10 → 5 items, total 15.
    let (items, total) = list_series(&pool, None, None, Some(10), Some(10))
        .await
        .unwrap();
    assert_eq!(items.len(), 5, "página 2 debe devolver los 5 restantes");
    assert_eq!(total, 15);

    // Filtro por tipo: total cuenta solo el tipo filtrado.
    let (items, total) = list_series(&pool, Some(SeriesType::Podcast), None, Some(10), Some(0))
        .await
        .unwrap();
    assert_eq!(items.len(), 3);
    assert_eq!(total, 3, "total con filtro type=podcast debe ser 3");
    assert!(items.iter().all(|s| s.r#type == SeriesType::Podcast));

    // Sin limit/offset: devuelve todo (comportamiento sitemap/reorder).
    let (items, total) = list_series(&pool, None, None, None, None).await.unwrap();
    assert_eq!(items.len(), 15);
    assert_eq!(total, 15);
}

#[tokio::test]
async fn series_repo_update() {
    let (pool, _dir) = test_pool().await;
    let series = NewSeries {
        slug: "update-test".to_string(),
        r#type: SeriesType::Post,
        title: "Original".to_string(),
        ..Default::default()
    };
    let created = create_series(&pool, &series).await.unwrap();
    assert_eq!(created.title, "Original");

    let updated = NewSeries {
        title: "Updated".to_string(),
        ..series.clone()
    };
    let result = update_series(&pool, &created.id.to_string(), &updated)
        .await
        .unwrap();
    assert_eq!(result.title, "Updated");
}

#[tokio::test]
async fn series_repo_delete() {
    let (pool, _dir) = test_pool().await;
    let series = NewSeries {
        slug: "delete-test".to_string(),
        r#type: SeriesType::Post,
        title: "To Delete".to_string(),
        ..Default::default()
    };
    let created = create_series(&pool, &series).await.unwrap();

    delete_series(&pool, &created.id.to_string()).await.unwrap();

    // Should not exist
    let result = get_by_id_series(&pool, &created.id.to_string()).await;
    assert!(result.is_err());
}

#[tokio::test]
async fn series_repo_normalize_slug() {
    let result = normalize_series_slug("  My-Blog-Name  ");
    assert_eq!(result.unwrap(), "my-blog-name");

    let err = normalize_series_slug("").unwrap_err();
    assert!(err.to_string().contains("slug es requerido"));

    let err = normalize_series_slug("invalid/SLUG").unwrap_err();
    assert!(err.to_string().contains("slug inválido"));
}
