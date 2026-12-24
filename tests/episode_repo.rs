//! Pruebas de episode repo (CRUD, find_by_number, find_by_slug, FTS search).
//! T1.11 de `openspec/changes/series-episodes-refactor/tasks.md`.

use skribo::content::repos::{
    create_episode, get_by_id_episode, get_by_number_episode, get_by_slug_episode,
    list_by_series_episode, list_pages_without_series, next_number_episode, publish_episode,
    search_fts_episode, NewEpisode,
};
use skribo::models::{EpisodeMeta, EpisodeStatus};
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
    sqlx::query("DELETE FROM episodes")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM series")
        .execute(&pool)
        .await
        .unwrap();
    // Create default series used by tests
    for (id, slug, title) in [(1i64, "s1", "Series 1"), (2i64, "s2", "Series 2")] {
        sqlx::query(
            "INSERT INTO series (id, slug, type, title, status) VALUES (?, ?, 'post', ?, 'draft')",
        )
        .bind(id)
        .bind(slug)
        .bind(title)
        .execute(&pool)
        .await
        .unwrap();
    }
    (pool, dir)
}

fn new_episode(series_id: i64, number: i32, season: i16, slug: &str, title: &str) -> NewEpisode {
    NewEpisode {
        series_id: Some(series_id),
        number,
        season,
        slug: slug.to_string(),
        title: title.to_string(),
        content_md: "# Test".to_string(),
        content_html: "<p>Test</p>".to_string(),
        excerpt: None,
        seo_title: None,
        seo_description: None,
        seo_json_ld: None,
        status: EpisodeStatus::Draft,
        published_at: None,
        scheduled_at: None,
        meta: skribo::models::EpisodeMeta::default(),
        sort_order: 0,
        template_name: "episode.html".to_string(),
    }
}

#[tokio::test]
async fn episode_repo_create_and_get() {
    let (pool, _dir) = test_pool().await;
    let ep = new_episode(1, 1, 1, "piloto", "Pilot Episode");
    let created = create_episode(&pool, &ep).await.unwrap();
    assert_eq!(created.title, "Pilot Episode");
    assert_eq!(created.number, 1);
    assert_eq!(created.series_id, Some(1));

    // Get by id
    let got = get_by_id_episode(&pool, &created.id.to_string())
        .await
        .unwrap();
    assert_eq!(got.title, "Pilot Episode");

    // Get by slug (need series first)
    let by_slug = get_by_slug_episode(&pool, 1, "piloto").await.unwrap();
    assert_eq!(by_slug.title, "Pilot Episode");
}

#[tokio::test]
async fn episode_repo_get_by_number() {
    let (pool, _dir) = test_pool().await;
    let ep1 = new_episode(1, 1, 1, "primer-eps", "First");
    create_episode(&pool, &ep1).await.unwrap();

    let ep2 = new_episode(1, 2, 1, "segundo-eps", "Second");
    create_episode(&pool, &ep2).await.unwrap();

    // Get by number
    let got = get_by_number_episode(&pool, 1, 1).await.unwrap();
    assert_eq!(got.title, "First");
    assert_eq!(got.number, 1);

    let got2 = get_by_number_episode(&pool, 1, 2).await.unwrap();
    assert_eq!(got2.title, "Second");
    assert_eq!(got2.number, 2);
}

#[tokio::test]
async fn episode_repo_list_by_series() {
    let (pool, _dir) = test_pool().await;

    // Create 3 episodes in series 1
    for i in 1..=3 {
        let ep = new_episode(1, i, 1, &format!("ep-{i}"), &format!("Episode {i}"));
        create_episode(&pool, &ep).await.unwrap();
    }

    // List all
    let all = list_by_series_episode(&pool, 1, None).await.unwrap();
    assert_eq!(all.len(), 3);

    // List with status filter = Draft
    let drafts = list_by_series_episode(&pool, 1, Some(EpisodeStatus::Draft))
        .await
        .unwrap();
    assert_eq!(drafts.len(), 3);
}

#[tokio::test]
async fn episode_repo_next_number() {
    let (pool, _dir) = test_pool().await;

    // Fresh series: next_number should be 1
    let n1 = next_number_episode(&pool, 1).await.unwrap();
    assert_eq!(n1, 1);

    // After creating an episode
    let ep = new_episode(1, 1, 1, "primer-eps", "First");
    create_episode(&pool, &ep).await.unwrap();

    // Next should be 2
    let n2 = next_number_episode(&pool, 1).await.unwrap();
    assert_eq!(n2, 2);
}

#[tokio::test]
async fn episode_repo_publish() {
    let (pool, _dir) = test_pool().await;
    let ep = new_episode(1, 1, 1, "to-publish", "To Publish");
    let created = create_episode(&pool, &ep).await.unwrap();
    assert_eq!(created.status, EpisodeStatus::Draft);

    // Publish
    let published = publish_episode(&pool, &created.id.to_string())
        .await
        .unwrap();
    assert_eq!(published.status, EpisodeStatus::Published);
    assert!(published.published_at.is_some());

    // Verify
    let got = get_by_id_episode(&pool, &created.id.to_string())
        .await
        .unwrap();
    assert_eq!(got.status, EpisodeStatus::Published);
    assert!(got.published_at.is_some());
}

#[tokio::test]
async fn episode_repo_search_fts() {
    let (pool, _dir) = test_pool().await;

    // Create episodes in different series
    let ep1 = new_episode(1, 1, 1, "docker-setup", "Docker Setup Episode");
    create_episode(&pool, &ep1).await.unwrap();

    let ep2 = new_episode(1, 2, 1, "k8s-deploy", "K8s Deploy Episode");
    create_episode(&pool, &ep2).await.unwrap();

    // Search for "docker"
    let res = search_fts_episode(&pool, "docker", 0, 10).await.unwrap();
    assert_eq!(res.total, 1);
    assert_eq!(res.items.len(), 1);
    assert_eq!(res.items[0].episode.title, "Docker Setup Episode");
    assert_eq!(res.items[0].series_slug, "s1");
    assert_eq!(res.items[0].series_title, "Series 1");

    // Search for "k8s"
    let res2 = search_fts_episode(&pool, "k8s", 0, 10).await.unwrap();
    assert_eq!(res2.total, 1);
    assert_eq!(res2.items[0].episode.title, "K8s Deploy Episode");

    // Search for nothing should return 0
    let res3 = search_fts_episode(&pool, "nonexistent", 0, 10)
        .await
        .unwrap();
    assert_eq!(res3.total, 0);
    assert_eq!(res3.items.len(), 0);
}

#[tokio::test]
async fn episode_repo_search_fts_preserves_meta() {
    let (pool, _dir) = test_pool().await;
    let mut ep = new_episode(1, 1, 1, "docker-meta", "Docker Meta Episode");
    ep.meta = EpisodeMeta {
        audio: None,
        video: None,
        software: None,
        gist_id: Some("abc123".to_string()),
        toc: vec![],
        custom: serde_json::json!({}),
    };
    create_episode(&pool, &ep).await.unwrap();

    let res = search_fts_episode(&pool, "docker", 0, 10).await.unwrap();
    assert_eq!(res.total, 1);
    assert_eq!(res.items.len(), 1);
    assert_eq!(res.items[0].episode.meta.gist_id.as_deref(), Some("abc123"));
}

// ─── PLAN-039: Page is Episode without series (series_id IS NULL) ──────────
// RED phase: estos tests fallan porque `episodes.series_id` es NOT NULL y
// `Episode::series_id` es `i64` (no `Option<i64>`).

#[tokio::test]
async fn episode_repo_create_episode_without_series() {
    let (pool, _dir) = test_pool().await;

    // Crear un episode sin serie (series_id = NULL): una "page"
    let ep = new_episode_without_series("about", "About");
    let created = create_episode(&pool, &ep).await.unwrap();

    // Verificar que se persistió con series_id NULL
    assert!(
        created.series_id.is_none(),
        "series_id debe ser None para una page"
    );
    assert_eq!(created.slug, "about");
    assert_eq!(created.title, "About");

    // Recuperar de la BD y verificar
    let fetched = get_by_id_episode(&pool, &created.id.to_string())
        .await
        .unwrap();
    assert!(
        fetched.series_id.is_none(),
        "series_id recuperado debe ser None"
    );
    assert_eq!(fetched.slug, "about");
}

#[tokio::test]
async fn episode_repo_list_pages_without_series() {
    let (pool, _dir) = test_pool().await;

    let ep1 = new_episode_without_series("about", "About");
    create_episode(&pool, &ep1).await.unwrap();
    let ep2 = new_episode_without_series("contacto", "Contacto");
    create_episode(&pool, &ep2).await.unwrap();

    // Crear un episode normal en serie 1 para verificar que no aparece
    let normal = new_episode(1, 1, 1, "normal-ep", "Normal Episode");
    create_episode(&pool, &normal).await.unwrap();

    // Listar solo episodes sin serie (pages)
    let pages = list_pages_without_series(&pool).await.unwrap();
    assert_eq!(
        pages.len(),
        2,
        "debe haber exactamente 2 pages sin serie (excluye episodes con serie)"
    );
    assert!(pages.iter().all(|p| p.series_id.is_none()));
}

#[tokio::test]
async fn episode_without_series_has_page_like_url() {
    let ep = new_episode_without_series("about", "About");

    // URL de una page sin serie: /about/ (slug directo, sin prefijo de serie)
    let url = skribo::public::urls::page_public_url(&ep.slug);
    assert_eq!(
        url, "/about/",
        "la URL de una page sin serie debe ser /<slug>/, sin prefijo de serie"
    );
}

// Helper: construir un NewEpisode sin serie (series_id = None)
fn new_episode_without_series(slug: &str, title: &str) -> NewEpisode {
    NewEpisode {
        series_id: None,
        number: 0,
        season: 1,
        slug: slug.to_string(),
        title: title.to_string(),
        content_md: "# Page".to_string(),
        content_html: "<p>Page</p>".to_string(),
        excerpt: None,
        seo_title: None,
        seo_description: None,
        seo_json_ld: None,
        status: EpisodeStatus::Draft,
        published_at: None,
        scheduled_at: None,
        meta: skribo::models::EpisodeMeta::default(),
        sort_order: 0,
        template_name: "page.html".to_string(),
    }
}
