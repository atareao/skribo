//! Pruebas de episode repo (CRUD, find_by_number, find_by_slug, FTS search).
//! T1.11 de `openspec/changes/series-episodes-refactor/tasks.md`.

use skribo::content::episode_repo::EpisodeListFilter;
use skribo::content::repos::{
    create_episode, get_by_id_episode, get_by_number_episode, get_by_slug_episode,
    list_by_series_episode, list_pages_without_series, next_number_episode, publish_episode,
    search_fts_episode, NewEpisode,
};
use skribo::models::{EpisodeMeta, EpisodeStatus};
use sqlx::{Row, SqlitePool};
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
        template: None,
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
    let (all, total) = list_by_series_episode(&pool, 1, EpisodeListFilter::default())
        .await
        .unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(total, 3);

    // List with status filter = Draft
    let (drafts, total) = list_by_series_episode(
        &pool,
        1,
        EpisodeListFilter {
            status: Some(EpisodeStatus::Draft),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(drafts.len(), 3);
    assert_eq!(total, 3);
}

/// #120: paginación real (limit/offset + total), filtros y orden en
/// `list_by_series`.
#[tokio::test]
async fn episode_repo_list_by_series_pagination_filters_sort() {
    let (pool, _dir) = test_pool().await;

    // 12 episodios en la serie: temporadas 1 y 2 con números 1-7 y 8-12
    // (UNIQUE(series_id, number): los números son únicos por serie).
    // Títulos mezclados para probar búsqueda case-insensitive.
    let titles = [
        "Docker desde cero",
        "Podcast semanal",
        "Kubernetes advanced",
        "Rust para principiantes",
        "Historia de Linux",
        "Docker compose",
        "Terminal tricks",
        "Zsh configuration",
        "Git workflows",
        "Podcast especial",
        "Neovim setup",
        "Servicio casero",
    ];
    let mut idx = 0usize;
    for (season, from, to) in [(1i16, 1i32, 7i32), (2, 8, 12)] {
        for number in from..=to {
            let ep = new_episode(
                1,
                number,
                season,
                &format!("ep-s{season}-n{number}"),
                titles[idx],
            );
            create_episode(&pool, &ep).await.unwrap();
            idx += 1;
        }
    }
    // Uno publicado para probar el filtro de estado.
    let row = sqlx::query("SELECT id FROM episodes WHERE series_id = 1 LIMIT 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    let published_id: i64 = row.try_get("id").unwrap();
    sqlx::query("UPDATE episodes SET status = 'published' WHERE id = ?")
        .bind(published_id)
        .execute(&pool)
        .await
        .unwrap();

    // Paginación: página 1 y 2 con total real.
    let (items, total) = list_by_series_episode(
        &pool,
        1,
        EpisodeListFilter {
            limit: Some(10),
            offset: Some(0),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(items.len(), 10);
    assert_eq!(total, 12);

    let (items, total) = list_by_series_episode(
        &pool,
        1,
        EpisodeListFilter {
            limit: Some(10),
            offset: Some(10),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(total, 12);

    // Orden por defecto: sort_order/season/number ASC → primero (1, 1),
    // último (2, 12). Preserva el orden original (drag-drop + identidad
    // editorial que usa la paginación pública de la landing).
    let (items, _) = list_by_series_episode(&pool, 1, EpisodeListFilter::default())
        .await
        .unwrap();
    assert_eq!((items[0].season, items[0].number), (1, 1));
    assert_eq!((items[1].season, items[1].number), (1, 2));
    assert_eq!(
        (items.last().unwrap().season, items.last().unwrap().number),
        (2, 12)
    );

    // Orden explícito season DESC → primero (2, 12).
    let (items, _) = list_by_series_episode(
        &pool,
        1,
        EpisodeListFilter {
            sort: Some("season".into()),
            order: Some("desc".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!((items[0].season, items[0].number), (2, 12));
    assert_eq!((items[1].season, items[1].number), (2, 11));
    assert_eq!(
        (items.last().unwrap().season, items.last().unwrap().number),
        (1, 1)
    );

    // Filtro por temporada.
    let (items, total) = list_by_series_episode(
        &pool,
        1,
        EpisodeListFilter {
            season: Some(2),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(items.len(), 5);
    assert_eq!(total, 5);
    assert!(items.iter().all(|e| e.season == 2));

    // Filtro por número.
    let (items, total) = list_by_series_episode(
        &pool,
        1,
        EpisodeListFilter {
            number: Some(3),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(
        items.len(),
        1,
        "número 3 existe una sola vez (único por serie)"
    );
    assert_eq!(total, 1);

    // Filtro por estado.
    let (items, total) = list_by_series_episode(
        &pool,
        1,
        EpisodeListFilter {
            status: Some(EpisodeStatus::Published),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(total, 1);
    assert_eq!(items[0].status, EpisodeStatus::Published);

    // Búsqueda por título case-insensitive.
    let (items, total) = list_by_series_episode(
        &pool,
        1,
        EpisodeListFilter {
            q: Some("DOCKER".to_string()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(items.len(), 2, "dos títulos contienen 'docker'");
    assert_eq!(total, 2);
    assert!(items
        .iter()
        .all(|e| e.title.to_lowercase().contains("docker")));

    // Orden explícito por título ascendente.
    let (items, _) = list_by_series_episode(
        &pool,
        1,
        EpisodeListFilter {
            sort: Some("title".to_string()),
            order: Some("asc".to_string()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let titles_asc: Vec<&str> = items.iter().map(|e| e.title.as_str()).collect();
    let mut sorted = titles_asc.clone();
    sorted.sort_unstable();
    assert_eq!(titles_asc, sorted);

    // Orden explícito inválido → fallback al default sin error.
    // Default: sort_order/season/number ASC → primero (1, 1).
    let (items, _) = list_by_series_episode(
        &pool,
        1,
        EpisodeListFilter {
            sort: Some("no_existe".to_string()),
            order: Some("lateral".to_string()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    assert_eq!((items[0].season, items[0].number), (1, 1));
    assert_eq!(
        (items.last().unwrap().season, items.last().unwrap().number),
        (2, 12)
    );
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
        template: Some("page.html".to_string()),
    }
}
