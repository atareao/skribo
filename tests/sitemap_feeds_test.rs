//! Tests de integración para sitemap-feeds (sitemap index cacheado + RSS/Atom/podcast).
//! Un test por escenario BDD de la spec `sitemap-feeds`.

use axum::http::StatusCode;
use axum_test::TestServer;
use skribo::config::AppConfig;
use skribo::content::db::create_post;
use skribo::content::models::{NewPost, PostStatus, PostType, Visibility};
use skribo::db::Database;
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

fn mk_post(slug: &str, post_type: PostType, title: &str) -> NewPost {
    NewPost {
        featured_media_id: None,
        external_id: None,
        slug: slug.to_string(),
        post_type,
        title: title.to_string(),
        summary: Some(format!("Resumen {slug}")),
        content_md: format!("# {title}"),
        status: PostStatus::Published,
        visibility: Visibility::Public,
        tutorial_id: None,
        chapter_order: 0,
        password_hash: None,
        // SEO fields
        meta_title: None,
        meta_description: None,
        canonical_url: None,
        og_title: None,
        og_description: None,
        og_image_id: None,
        robots_noindex: 0,
        focus_keyword: None,
        template_name: None,
        podcast: None,
        software: None,
        term_slugs: Vec::new(),
    }
}

async fn seed(db: &Database, input: NewPost) -> skribo::content::Post {
    create_post(&db.write_pool, &input).await.unwrap()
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
    // extracción simple de <loc>...</loc> suficiente para aserciones de test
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

// ── Escenario: Sitemap inclusion ────────────────────────────────────────────

#[tokio::test]
async fn sitemap_index_includes_only_published_public_posts() {
    let (server, _dir, db) = create_test_server().await;
    seed(&db, mk_post("pub-ok", PostType::Post, "Publicado")).await;
    let mut draft = mk_post("draft-no", PostType::Post, "Borrador");
    draft.status = PostStatus::Draft;
    seed(&db, draft).await;
    let mut private = mk_post("priv-no", PostType::Post, "Privado");
    private.visibility = Visibility::Private;
    seed(&db, private).await;

    let res = server.get("/sitemap.xml").await;
    assert_eq!(res.status_code(), StatusCode::OK, "body: {}", res.text());
    let body = res.text();
    assert_valid_xml(&body, "sitemap index");
    assert!(
        body.contains("sitemapindex"),
        "debe ser un sitemap index: {body}"
    );

    // seguir el/los hijos
    let locs = extract_locs(&body);
    assert!(
        !locs.is_empty(),
        "index debe referenciar sitemaps hijos: {body}"
    );
    let mut all_urls = String::new();
    for loc in &locs {
        // loc es absoluta; convertir a path para el test server
        let path = loc
            .strip_prefix("https://skribo.example")
            .unwrap_or(loc.as_str());
        let child = server.get(path).await;
        assert_eq!(
            child.status_code(),
            StatusCode::OK,
            "child {path}: {}",
            child.text()
        );
        let child_body = child.text();
        assert_valid_xml(&child_body, &format!("sitemap child {path}"));
        assert!(
            child_body.contains("<urlset"),
            "hijo debe ser urlset: {child_body}"
        );
        all_urls.push_str(&child_body);
    }

    assert!(
        all_urls.contains("https://skribo.example/post/pub-ok/"),
        "debe incluir post publicado público: {all_urls}"
    );
    assert!(
        !all_urls.contains("draft-no"),
        "no debe incluir draft: {all_urls}"
    );
    assert!(
        !all_urls.contains("priv-no"),
        "no debe incluir privado: {all_urls}"
    );
}

// ── Escenario: Feed listing ─────────────────────────────────────────────────

#[tokio::test]
async fn rss_and_atom_feeds_list_latest_posts_with_dates() {
    let (server, _dir, db) = create_test_server().await;
    seed(&db, mk_post("feed-a", PostType::Post, "Feed A")).await;
    seed(&db, mk_post("feed-b", PostType::Post, "Feed B")).await;
    let mut draft = mk_post("feed-draft", PostType::Post, "Feed Draft");
    draft.status = PostStatus::Draft;
    seed(&db, draft).await;

    // RSS
    let res = server.get("/feed.xml").await;
    assert_eq!(
        res.status_code(),
        StatusCode::OK,
        "rss body: {}",
        res.text()
    );
    let rss = res.text();
    assert_valid_xml(&rss, "rss feed");
    assert!(rss.contains("<rss"), "debe ser RSS: {rss}");
    assert!(rss.contains("Feed A"), "rss incluye post: {rss}");
    assert!(rss.contains("Feed B"), "rss incluye post: {rss}");
    assert!(!rss.contains("Feed Draft"), "rss excluye draft: {rss}");
    assert!(
        rss.contains("<pubDate>") || rss.contains("<pubdate>"),
        "rss debe tener pubDate: {rss}"
    );
    assert!(
        rss.contains("https://skribo.example/post/feed-a/"),
        "rss URL absoluta: {rss}"
    );

    // Atom
    let res = server.get("/atom.xml").await;
    assert_eq!(
        res.status_code(),
        StatusCode::OK,
        "atom body: {}",
        res.text()
    );
    let atom = res.text();
    assert_valid_xml(&atom, "atom feed");
    assert!(atom.contains("<feed"), "debe ser Atom: {atom}");
    assert!(atom.contains("Feed A"), "atom incluye post: {atom}");
    assert!(!atom.contains("Feed Draft"), "atom excluye draft: {atom}");
    assert!(
        atom.contains("<updated>"),
        "atom debe tener updated: {atom}"
    );
}

// ── Escenario: Podcast feed structure ───────────────────────────────────────

#[tokio::test]
async fn podcast_feed_uses_enclosure_and_guid() {
    let (server, _dir, db) = create_test_server().await;
    let mut p = mk_post("ep-1", PostType::Podcast, "Episodio 1");
    p.podcast = Some(skribo::content::models::PodcastMeta {
        audio_url: "https://cdn.example/ep1.mp3".to_string(),
        audio_type: "audio/mpeg".to_string(),
        duration_seconds: 3600,
        episode_number: Some(1),
        season_number: Some(1),
        episode_type: Some("full".to_string()),
        explicit: false,
        guid: Some("guid-ep-1".to_string()),
    });
    seed(&db, p).await;

    let res = server.get("/podcast/feed.xml").await;
    assert_eq!(
        res.status_code(),
        StatusCode::OK,
        "podcast body: {}",
        res.text()
    );
    let body = res.text();
    assert_valid_xml(&body, "podcast feed");
    assert!(body.contains("<rss"), "podcast feed es RSS: {body}");
    assert!(body.contains("enclosure"), "debe tener enclosure: {body}");
    assert!(
        body.contains("https://cdn.example/ep1.mp3"),
        "enclosure apunta al audio: {body}"
    );
    assert!(body.contains("<guid"), "debe tener guid: {body}");
    assert!(body.contains("guid-ep-1"), "guid valor: {body}");
}

// ── Escenario: Cache serving ────────────────────────────────────────────────

#[tokio::test]
async fn sitemap_served_from_ram_cache_without_hitting_db() {
    let (server, _dir, db) = create_test_server().await;
    seed(&db, mk_post("cache-uno", PostType::Post, "Cache Uno")).await;

    // Primera petición: construye y cachea.
    let first = server.get("/sitemap.xml").await;
    assert_eq!(first.status_code(), StatusCode::OK);
    let first_body = first.text();
    assert_valid_xml(&first_body, "sitemap first");

    // Resolver hijo para confirmar contenido cacheado de extremo a extremo.
    let locs = extract_locs(&first_body);
    assert!(!locs.is_empty());
    let child_path = locs[0]
        .strip_prefix("https://skribo.example")
        .unwrap_or(&locs[0]);
    let child_first = server.get(child_path).await.text();
    assert!(child_first.contains("cache-uno"));

    // Mutamos la BD POR DEBAJO (sin pasar por handlers/API, por tanto sin invalidar caché).
    let extra = mk_post("cache-dos-sorpresa", PostType::Post, "Sorpresa");
    // insertamos directo en SQL para saltarnos cualquier hook de invalidación
    let id = uuid::Uuid::now_v7().to_string();
    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at, created_at, updated_at, chapter_order) VALUES (?, ?, 'post', ?, ?, '# x', '<p>x</p>', 'published', 'public', ?, ?, ?, 0)",
    )
    .bind(&id)
    .bind("cache-dos-sorpresa")
    .bind("Sorpresa")
    .bind("s")
    .bind(&now)
    .bind(&now)
    .bind(&now)
    .execute(&db.write_pool)
    .await
    .unwrap();
    let _ = extra; // silencio warning

    // Segunda petición: debe servir EXACTAMENTE lo mismo desde RAM (sin ver la mutación).
    let second = server.get("/sitemap.xml").await;
    let second_body = second.text();
    assert_eq!(
        first_body, second_body,
        "la segunda respuesta debe ser idéntica (servida desde caché RAM, sin golpear BD)"
    );
    let child_second = server.get(child_path).await.text();
    assert_eq!(
        child_first, child_second,
        "el sitemap hijo también debe venir de caché RAM"
    );
    assert!(
        !child_second.contains("cache-dos-sorpresa"),
        "la mutación directa en BD no debe aparecer: la caché no se invalidó"
    );
}
