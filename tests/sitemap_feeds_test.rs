//! Tests de integración para sitemap-feeds (modelo nuevo: series/episodes/pages).
//! Fase 3.2 — T3.12.

use axum::http::StatusCode;
use axum_test::TestServer;
use skribo::config::AppConfig;
use skribo::content::episode_repo::{
    create as create_episode, publish as publish_episode, NewEpisode,
};
use skribo::content::page_repo::{create as create_page, publish as publish_page, NewPage};
use skribo::content::series_repo::{create as create_series, NewSeries};
use skribo::db::Database;
use skribo::models::episode::EpisodeStatus;
use skribo::models::meta::{AudioMeta, EpisodeMeta};
use skribo::models::page::PageStatus;
use skribo::models::series::{SeriesStatus, SeriesType};
use skribo::web::create_router;
use std::sync::Arc;
use tempfile::TempDir;

async fn create_test_server() -> (TestServer, Arc<TempDir>, Database) {
    let dir = Arc::new(TempDir::new().unwrap());
    let db_path = dir.path().join("test.db");
    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_path: db_path.clone(),
        media_dir: dir.path().join("media"),
        log_level: "info".to_string(),
        log_format: "json".to_string(),
        trust_proxy: false,
    };
    std::fs::create_dir_all(&config.media_dir).unwrap();

    let db = Database::new(&db_path).await.unwrap();
    db.migrate().await.unwrap();

    let settings = skribo::config::settings::SettingsStore::new(&db)
        .await
        .unwrap();
    settings
        .set_many(&[
            ("auth.setup_completed", "true", false, "auth", None),
            (
                "general.site_url",
                "https://skribo.example",
                false,
                "general",
                None,
            ),
            ("general.site_title", "Skribo Test", false, "general", None),
            (
                "general.site_description",
                "Sitio de prueba",
                false,
                "general",
                None,
            ),
            ("general.author_name", "Lorenzo", false, "general", None),
        ])
        .await
        .unwrap();
    settings.reload().await.unwrap();

    let router = create_router(db.clone(), config, settings).await.unwrap();
    let server = TestServer::new(router);
    (server, dir, db)
}

async fn seed_series(
    db: &Database,
    slug: &str,
    r#type: SeriesType,
    title: &str,
) -> skribo::models::series::Series {
    create_series(
        &db.write_pool,
        &NewSeries {
            slug: slug.to_string(),
            r#type,
            title: title.to_string(),
            description: Some(format!("Desc {slug}")),
            status: SeriesStatus::Published,
            ..Default::default()
        },
    )
    .await
    .unwrap()
}

async fn seed_episode(
    db: &Database,
    series_id: i64,
    number: i32,
    slug: &str,
    title: &str,
    published_at: &str,
    meta: EpisodeMeta,
) -> skribo::models::episode::Episode {
    let ep = create_episode(
        &db.write_pool,
        &NewEpisode {
            series_id: Some(series_id),
            number,
            season: 1,
            slug: slug.to_string(),
            title: title.to_string(),
            content_md: format!("# {title}"),
            content_html: format!("<p>{title}</p>"),
            excerpt: Some(format!("Resumen {slug}")),
            status: EpisodeStatus::Draft,
            meta,
            ..Default::default()
        },
    )
    .await
    .unwrap();
    let ep = publish_episode(&db.write_pool, &ep.id.to_string())
        .await
        .unwrap();
    // Fijar published_at/updated_at determinista.
    sqlx::query("UPDATE episodes SET published_at = ?, updated_at = ? WHERE id = ?")
        .bind(published_at)
        .bind(published_at)
        .bind(ep.id)
        .execute(&db.write_pool)
        .await
        .unwrap();
    ep
}

async fn seed_page(db: &Database, slug: &str, title: &str) -> skribo::models::page::Page {
    let page = create_page(
        &db.write_pool,
        &NewPage {
            slug: slug.to_string(),
            title: title.to_string(),
            content_md: format!("# {title}"),
            content_html: format!("<p>{title}</p>"),
            seo_title: None,
            seo_description: None,
            seo_json_ld: None,
            status: PageStatus::Draft,
            template: "page.html.j2".to_string(),
        },
    )
    .await
    .unwrap();
    publish_page(&db.write_pool, &page.id.to_string())
        .await
        .unwrap()
}

fn assert_valid_xml(body: &str, ctx: &str) {
    let mut reader = quick_xml::Reader::from_str(body);
    reader.config_mut().trim_text(true);
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Eof) => break,
            Ok(_) => {}
            Err(e) => panic!("{ctx}: XML mal formado: {e}\n---\n{body}\n---"),
        }
    }
}

fn extract_locs(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<loc>") {
        let after = &rest[start + 5..];
        if let Some(end) = after.find("</loc>") {
            out.push(after[..end].to_string());
            rest = &after[end + 6..];
        } else {
            break;
        }
    }
    out
}

#[tokio::test]
async fn sitemap_index_includes_series_and_pages() {
    let (server, _dir, db) = create_test_server().await;
    let series = seed_series(&db, "mi-blog", SeriesType::Post, "Mi Blog").await;
    seed_episode(
        &db,
        series.id,
        1,
        "hola",
        "Hola",
        "2026-01-01 00:00:00",
        EpisodeMeta::default(),
    )
    .await;
    seed_page(&db, "about", "Acerca de").await;

    let res = server.get("/sitemap.xml").await;
    assert_eq!(res.status_code(), StatusCode::OK, "body: {}", res.text());
    assert_eq!(
        res.headers().get("content-type").unwrap().to_str().unwrap(),
        "application/xml; charset=utf-8"
    );
    let body = res.text();
    assert_valid_xml(&body, "sitemap index");
    assert!(
        body.contains("sitemapindex"),
        "debe ser sitemap index: {body}"
    );
    let locs = extract_locs(&body);
    assert!(
        locs.iter()
            .any(|l| l == "https://skribo.example/sitemap/mi-blog.xml"),
        "index debe incluir serie: {body}"
    );
    assert!(
        locs.iter()
            .any(|l| l == "https://skribo.example/sitemap/pages.xml"),
        "index debe incluir pages: {body}"
    );
}

#[tokio::test]
async fn sitemap_series_child_lists_published_episodes() {
    let (server, _dir, db) = create_test_server().await;
    let series = seed_series(&db, "mi-blog", SeriesType::Post, "Mi Blog").await;
    seed_episode(
        &db,
        series.id,
        1,
        "hola",
        "Hola",
        "2026-01-01 00:00:00",
        EpisodeMeta::default(),
    )
    .await;
    // Draft no debe aparecer.
    let _draft = create_episode(
        &db.write_pool,
        &NewEpisode {
            series_id: Some(series.id),
            number: 2,
            season: 1,
            slug: "borrador".to_string(),
            title: "Borrador".to_string(),
            content_md: "md".to_string(),
            content_html: "<p>md</p>".to_string(),
            excerpt: None,
            status: EpisodeStatus::Draft,
            meta: EpisodeMeta::default(),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    let res = server.get("/sitemap/mi-blog.xml").await;
    assert_eq!(res.status_code(), StatusCode::OK, "body: {}", res.text());
    let body = res.text();
    assert_valid_xml(&body, "sitemap series");
    assert!(body.contains("<urlset"), "debe ser urlset: {body}");
    assert!(
        body.contains("https://skribo.example/mi-blog/hola/"),
        "debe incluir episodio publicado: {body}"
    );
    assert!(body.contains("<lastmod>"), "debe incluir lastmod: {body}");
    assert!(!body.contains("borrador"), "no debe incluir draft: {body}");

    // Serie inexistente -> 404
    let res = server.get("/sitemap/no-existe.xml").await;
    assert_eq!(res.status_code(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn sitemap_pages_child_lists_published_pages() {
    let (server, _dir, db) = create_test_server().await;
    seed_page(&db, "about", "Acerca de").await;
    // Draft no debe aparecer.
    let _draft = create_page(
        &db.write_pool,
        &NewPage {
            slug: "borrador".to_string(),
            title: "Borrador".to_string(),
            content_md: "md".to_string(),
            content_html: "<p>md</p>".to_string(),
            seo_title: None,
            seo_description: None,
            seo_json_ld: None,
            status: PageStatus::Draft,
            template: "page.html.j2".to_string(),
        },
    )
    .await
    .unwrap();

    let res = server.get("/sitemap/pages.xml").await;
    assert_eq!(res.status_code(), StatusCode::OK, "body: {}", res.text());
    let body = res.text();
    assert_valid_xml(&body, "sitemap pages");
    assert!(
        body.contains("https://skribo.example/about/"),
        "debe incluir página publicada: {body}"
    );
    assert!(
        !body.contains("/borrador/"),
        "no debe incluir draft: {body}"
    );
}

#[tokio::test]
async fn rss_and_atom_feeds_list_latest_episodes_with_dates() {
    let (server, _dir, db) = create_test_server().await;
    let series = seed_series(&db, "mi-blog", SeriesType::Post, "Mi Blog").await;
    seed_episode(
        &db,
        series.id,
        1,
        "ep-a",
        "Feed A",
        "2026-01-01 00:00:00",
        EpisodeMeta::default(),
    )
    .await;
    seed_episode(
        &db,
        series.id,
        2,
        "ep-b",
        "Feed B",
        "2026-01-02 00:00:00",
        EpisodeMeta::default(),
    )
    .await;
    // Draft no debe aparecer.
    let _draft = create_episode(
        &db.write_pool,
        &NewEpisode {
            series_id: Some(series.id),
            number: 3,
            season: 1,
            slug: "ep-draft".to_string(),
            title: "Feed Draft".to_string(),
            content_md: "md".to_string(),
            content_html: "<p>md</p>".to_string(),
            excerpt: None,
            status: EpisodeStatus::Draft,
            meta: EpisodeMeta::default(),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    let res = server.get("/feed.xml").await;
    assert_eq!(
        res.status_code(),
        StatusCode::OK,
        "rss body: {}",
        res.text()
    );
    assert_eq!(
        res.headers().get("content-type").unwrap().to_str().unwrap(),
        "application/xml; charset=utf-8"
    );
    let rss = res.text();
    assert_valid_xml(&rss, "rss feed");
    assert!(rss.contains("<rss"), "debe ser RSS: {rss}");
    assert!(rss.contains("Feed A"));
    assert!(rss.contains("Feed B"));
    assert!(!rss.contains("Feed Draft"));
    assert!(rss.contains("<pubDate>") || rss.contains("<pubdate>"));
    assert!(
        rss.contains("https://skribo.example/mi-blog/ep-a/"),
        "rss URL absoluta episodio: {rss}"
    );

    let res = server.get("/atom.xml").await;
    assert_eq!(
        res.status_code(),
        StatusCode::OK,
        "atom body: {}",
        res.text()
    );
    let atom = res.text();
    assert_valid_xml(&atom, "atom feed");
    assert!(atom.contains("<feed"));
    assert!(atom.contains("Feed A"));
    assert!(!atom.contains("Feed Draft"));
    assert!(atom.contains("<updated>"));
}

#[tokio::test]
async fn podcast_feed_per_series_uses_enclosure_and_itunes() {
    let (server, _dir, db) = create_test_server().await;
    let series = seed_series(&db, "mi-podcast", SeriesType::Podcast, "Mi Podcast").await;
    let meta = EpisodeMeta {
        audio: Some(AudioMeta {
            url: "https://cdn.example/ep1.mp3".to_string(),
            duration: Some(3600),
            guid: Some("guid-ep-1".to_string()),
            size_bytes: Some(12345),
            mime: Some("audio/mpeg".to_string()),
        }),
        ..Default::default()
    };
    seed_episode(
        &db,
        series.id,
        1,
        "ep-1",
        "Episodio 1",
        "2026-01-01 00:00:00",
        meta,
    )
    .await;

    let res = server.get("/mi-podcast.xml").await;
    assert_eq!(
        res.status_code(),
        StatusCode::OK,
        "podcast body: {}",
        res.text()
    );
    let body = res.text();
    assert_valid_xml(&body, "podcast feed");
    assert!(body.contains("<rss"), "podcast feed es RSS: {body}");
    assert!(body.contains("xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\""));
    assert!(
        body.contains("<itunes:author>"),
        "debe tener itunes:author: {body}"
    );
    assert!(body.contains("enclosure"), "debe tener enclosure: {body}");
    assert!(body.contains("https://cdn.example/ep1.mp3"));
    assert!(body.contains("length=\"12345\""));
    assert!(body.contains("type=\"audio/mpeg\""));
    assert!(body.contains("<guid"), "debe tener guid: {body}");
    assert!(body.contains("guid-ep-1"));
    assert!(
        body.contains("<itunes:duration>3600</itunes:duration>"),
        "debe tener itunes:duration: {body}"
    );
    assert!(body.contains("<itunes:episode>1</itunes:episode>"));
    assert!(body.contains("<itunes:season>1</itunes:season>"));
    assert!(body.contains("rel=\"self\""));
    assert!(body.contains("/mi-podcast.xml"));

    // Ruta legacy retirada.
    let res = server.get("/podcast/feed.xml").await;
    assert_eq!(
        res.status_code(),
        StatusCode::NOT_FOUND,
        "legacy /podcast/feed.xml debe retirarse"
    );
}

#[tokio::test]
async fn nonexistent_series_feed_returns_404() {
    let (server, _dir, _db) = create_test_server().await;
    let res = server.get("/no-existe.xml").await;
    assert_eq!(res.status_code(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn sitemap_series_reflects_episode_delete() {
    let (server, _dir, db) = create_test_server().await;
    let series = seed_series(&db, "mi-blog", SeriesType::Post, "Mi Blog").await;
    let ep = seed_episode(
        &db,
        series.id,
        1,
        "hola",
        "Hola",
        "2026-01-01 00:00:00",
        EpisodeMeta::default(),
    )
    .await;

    // Fuente única de URL: misma forma que episode_public_url(series_slug, slug, number).
    let loc = format!("https://skribo.example/{}/{}/", series.slug, ep.slug);

    let before = server.get("/sitemap/mi-blog.xml").await;
    assert_eq!(
        before.status_code(),
        StatusCode::OK,
        "body: {}",
        before.text()
    );
    let before_body = before.text();
    assert!(
        before_body.contains(&loc),
        "sitemap inicial incluye el episodio: {before_body}"
    );

    skribo::content::episode_repo::delete(&db.write_pool, &ep.id.to_string())
        .await
        .unwrap();

    let after = server.get("/sitemap/mi-blog.xml").await;
    assert_eq!(
        after.status_code(),
        StatusCode::OK,
        "body: {}",
        after.text()
    );
    let after_body = after.text();
    assert!(
        !after_body.contains(&loc),
        "tras borrar, el sitemap ya no incluye el episodio: {after_body}"
    );
}

// ── issue #115: slug "podcast" debe resolverse por el resolutor genérico ────
// (fix-podcast-reserved-slug): regresión del feed canónico de podcast. La serie
// publicada con slug "podcast" debe servir /podcast.xml con 200 (RSS válido),
// no un 404 derivado del bloqueo por is_reserved_slug.

/// Serie publicada con slug "podcast" tipo Podcast con un episodio →
/// GET /podcast.xml devuelve 200 y RSS válido con el episodio.
#[tokio::test]
async fn podcast_feed_for_podcast_slug_returns_200() {
    let (server, _dir, db) = create_test_server().await;
    let series = seed_series(&db, "podcast", SeriesType::Podcast, "Podcast Principal").await;
    let meta = EpisodeMeta {
        audio: Some(AudioMeta {
            url: "https://cdn.example/podcast-ep1.mp3".to_string(),
            duration: Some(1800),
            guid: Some("guid-podcast-ep-1".to_string()),
            size_bytes: Some(9999),
            mime: Some("audio/mpeg".to_string()),
        }),
        ..Default::default()
    };
    seed_episode(
        &db,
        series.id,
        1,
        "episodio-1",
        "Episodio Uno",
        "2026-01-01 00:00:00",
        meta,
    )
    .await;

    let res = server.get("/podcast.xml").await;
    assert_eq!(
        res.status_code(),
        StatusCode::OK,
        "podcast feed body: {}",
        res.text()
    );
    let body = res.text();
    assert_valid_xml(&body, "podcast feed");
    assert!(body.contains("<rss"), "podcast feed es RSS: {body}");
    assert!(
        body.contains("Podcast Principal"),
        "channel title must appear: {body}"
    );
    assert!(
        body.contains("https://cdn.example/podcast-ep1.mp3"),
        "enclosure url must appear: {body}"
    );
}
