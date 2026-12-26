//! Integration tests for FTS5 search (episodes_fts triggers + unified search).
//! T2.1 + T2.3 of `openspec/changes/series-episodes-refactor/tasks.md`.

use skribo::content::repos::{
    create_episode, create_series, delete_episode, search_fts_episode, update_episode,
};
use skribo::content::series_repo::NewSeries;
use skribo::models::{EpisodeStatus, SeriesStatus, SeriesType};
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
    // Clean seeded data so tests start from a known state.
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

fn new_series(slug: &str, r#type: SeriesType, title: &str) -> NewSeries {
    NewSeries {
        slug: slug.to_string(),
        r#type,
        title: title.to_string(),
        description: None,
        description_html: None,
        cover_image: None,
        seo_title: None,
        seo_description: None,
        seo_json_ld: None,
        intro_content_md: None,
        intro_content_html: None,
        allow_comments_on_intro: false,
        default_season: 1,
        status: SeriesStatus::Published,
        template: None,
        episode_template: None,
    }
}

fn new_episode(
    series_id: i64,
    number: i32,
    season: i16,
    slug: &str,
    title: &str,
    content_html: &str,
) -> skribo::content::repos::NewEpisode {
    skribo::content::repos::NewEpisode {
        series_id: Some(series_id),
        number,
        season,
        slug: slug.to_string(),
        title: title.to_string(),
        content_md: "# Test".to_string(),
        content_html: content_html.to_string(),
        excerpt: None,
        seo_title: None,
        seo_description: None,
        seo_json_ld: None,
        status: EpisodeStatus::Published,
        published_at: None,
        scheduled_at: None,
        meta: skribo::models::EpisodeMeta::default(),
        sort_order: 0,
        template: None,
    }
}

/// T2.1: FTS5 triggers fire on episode CRUD (INSERT/UPDATE/DELETE).
#[tokio::test]
async fn fts_triggers_fire_on_episode_crud() {
    let (pool, _dir) = test_pool().await;
    let blog = create_series(&pool, &new_series("blog", SeriesType::Post, "Blog"))
        .await
        .unwrap();

    // INSERT -> searchable
    let ep = new_episode(
        blog.id,
        1,
        1,
        "hola-mundo",
        "Hola Mundo",
        "<p>Contenido inicial</p>",
    );
    let created = create_episode(&pool, &ep).await.unwrap();

    let res = search_fts_episode(&pool, "hola", 0, 10).await.unwrap();
    assert_eq!(res.total, 1);
    assert_eq!(res.items.len(), 1);
    assert_eq!(res.items[0].episode.id, created.id);

    // UPDATE title -> new title searchable, old title no longer matches
    let mut updated_input = new_episode(
        blog.id,
        1,
        1,
        "hola-mundo",
        "Adios Mundo",
        "<p>Contenido inicial</p>",
    );
    updated_input.number = created.number;
    updated_input.season = created.season;
    let updated = update_episode(&pool, &created.id.to_string(), &updated_input)
        .await
        .unwrap();
    assert_eq!(updated.title, "Adios Mundo");

    let res_old = search_fts_episode(&pool, "hola", 0, 10).await.unwrap();
    assert_eq!(res_old.total, 0);
    assert_eq!(res_old.items.len(), 0);

    let res_new = search_fts_episode(&pool, "adios", 0, 10).await.unwrap();
    assert_eq!(res_new.total, 1);
    assert_eq!(res_new.items[0].episode.id, created.id);

    // DELETE -> no longer appears
    delete_episode(&pool, &created.id.to_string())
        .await
        .unwrap();
    let res_after_delete = search_fts_episode(&pool, "adios", 0, 10).await.unwrap();
    assert_eq!(res_after_delete.total, 0);
    assert!(res_after_delete.items.is_empty());
}

/// T2.3: unified results across series types with series context.
#[tokio::test]
async fn search_fts_returns_unified_results_with_series_context() {
    let (pool, _dir) = test_pool().await;
    let blog = create_series(&pool, &new_series("blog", SeriesType::Post, "Blog"))
        .await
        .unwrap();
    let podcast = create_series(
        &pool,
        &new_series("atareao", SeriesType::Podcast, "Atareao con Linux"),
    )
    .await
    .unwrap();
    let show = create_series(
        &pool,
        &new_series("docker", SeriesType::Show, "Docker Show"),
    )
    .await
    .unwrap();

    create_episode(
        &pool,
        &new_episode(
            blog.id,
            1,
            1,
            "docker-en-blog",
            "Docker en el blog",
            "<p>docker intro</p>",
        ),
    )
    .await
    .unwrap();
    create_episode(
        &pool,
        &new_episode(
            podcast.id,
            42,
            3,
            "docker-en-podcast",
            "Docker en podcast",
            "<p>docker audio</p>",
        ),
    )
    .await
    .unwrap();
    create_episode(
        &pool,
        &new_episode(
            show.id,
            7,
            1,
            "docker-en-show",
            "Docker en show",
            "<p>docker video</p>",
        ),
    )
    .await
    .unwrap();

    let res = search_fts_episode(&pool, "docker", 0, 20).await.unwrap();
    assert_eq!(res.total, 3);
    assert_eq!(res.items.len(), 3);

    // Must include items from all series types.
    let types: std::collections::BTreeSet<String> =
        res.items.iter().map(|i| i.r#type.clone()).collect();
    assert!(types.contains("post"));
    assert!(types.contains("podcast"));
    assert!(types.contains("show"));

    // Each item carries series context + episode identity fields.
    for item in &res.items {
        assert!(!item.series_slug.is_empty());
        assert!(!item.series_title.is_empty());
        assert!(!item.r#type.is_empty());
        assert!(item.episode.series_id.is_some());
        assert!(item.episode.number > 0);
        assert!(item.episode.season >= 1);
        assert!(!item.episode.title.is_empty());
    }

    // Spot-check the podcast item specifically (number/season/series).
    let podcast_item = res
        .items
        .iter()
        .find(|i| i.r#type == "podcast")
        .expect("podcast item present");
    assert_eq!(podcast_item.episode.series_id, Some(podcast.id));
    assert_eq!(podcast_item.series_slug, "atareao");
    assert_eq!(podcast_item.series_title, "Atareao con Linux");
    assert_eq!(podcast_item.episode.number, 42);
    assert_eq!(podcast_item.episode.season, 3);
    assert_eq!(podcast_item.episode.title, "Docker en podcast");
}

/// T2.3: relevance ordering (title match ranks above body-only match).
#[tokio::test]
async fn search_fts_orders_by_relevance_rank() {
    let (pool, _dir) = test_pool().await;
    let blog = create_series(&pool, &new_series("blog", SeriesType::Post, "Blog"))
        .await
        .unwrap();

    // Body-only match (title does not contain the term).
    create_episode(
        &pool,
        &new_episode(
            blog.id,
            1,
            1,
            "body-only",
            "Una nota general",
            "<p>Este contenido habla de kubernetes en detalle.</p>",
        ),
    )
    .await
    .unwrap();
    // Title match (term appears in title; shorter field -> strong bm25 signal).
    create_episode(
        &pool,
        &new_episode(
            blog.id,
            2,
            1,
            "title-match",
            "Kubernetes guia",
            "<p>Resumen breve.</p>",
        ),
    )
    .await
    .unwrap();

    let res = search_fts_episode(&pool, "kubernetes", 0, 10)
        .await
        .unwrap();
    assert_eq!(res.total, 2);
    assert_eq!(res.items.len(), 2);
    // Deterministic: first result is the title-match episode.
    assert_eq!(res.items[0].episode.slug, "title-match");
    assert_eq!(res.items[1].episode.slug, "body-only");
}

/// T2.3: pagination (limit/offset) with stable total.
#[tokio::test]
async fn search_fts_paginates() {
    let (pool, _dir) = test_pool().await;
    let blog = create_series(&pool, &new_series("blog", SeriesType::Post, "Blog"))
        .await
        .unwrap();

    for i in 1..=5 {
        create_episode(
            &pool,
            &new_episode(
                blog.id,
                i,
                1,
                &format!("rust-{i}"),
                &format!("Rust tip {i}"),
                "<p>rust programming</p>",
            ),
        )
        .await
        .unwrap();
    }

    let page1 = search_fts_episode(&pool, "rust", 0, 2).await.unwrap();
    assert_eq!(page1.total, 5);
    assert_eq!(page1.items.len(), 2);
    assert_eq!(page1.offset, 0);
    assert_eq!(page1.limit, 2);

    let page2 = search_fts_episode(&pool, "rust", 2, 2).await.unwrap();
    assert_eq!(page2.total, 5);
    assert_eq!(page2.items.len(), 2);
    assert_eq!(page2.offset, 2);
    assert_eq!(page2.limit, 2);

    let page3 = search_fts_episode(&pool, "rust", 4, 2).await.unwrap();
    assert_eq!(page3.total, 5);
    assert_eq!(page3.items.len(), 1);

    // Pages are disjoint.
    let ids1: std::collections::BTreeSet<i64> = page1.items.iter().map(|i| i.episode.id).collect();
    let ids2: std::collections::BTreeSet<i64> = page2.items.iter().map(|i| i.episode.id).collect();
    assert!(ids1.is_disjoint(&ids2));
}

/// T2.3: empty / no match.
#[tokio::test]
async fn search_fts_no_match_returns_empty() {
    let (pool, _dir) = test_pool().await;
    let blog = create_series(&pool, &new_series("blog", SeriesType::Post, "Blog"))
        .await
        .unwrap();
    create_episode(
        &pool,
        &new_episode(blog.id, 1, 1, "algo", "Algo", "<p>contenido</p>"),
    )
    .await
    .unwrap();

    let res = search_fts_episode(&pool, "zzzznomatch", 0, 10)
        .await
        .unwrap();
    assert_eq!(res.total, 0);
    assert!(res.items.is_empty());
    assert_eq!(res.offset, 0);
    assert_eq!(res.limit, 10);
}
