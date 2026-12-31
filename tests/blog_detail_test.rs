//! Paridad del **detalle de artículo** (`post.html`) con el real de
//! atareao.es (D2).
//!
//! El detalle real de un artículo (`/{categoria}/{slug}/`, en skribo
//! `/{serie}/{slug}/`) lleva: `entry-header` con `h1.entry-title` +
//! `atareao-views`, `entry-meta` (posted-on con fecha ES + autor +
//! comentarios), `post-thumbnail` (imagen destacada), `entry-content`,
//! `post-navigation` ("Anterior:"/"Siguiente:" + título) y comentarios.
//!
//! **Sin** player (el artículo no lleva audio), **sin** breadcrumb de
//! serie/temporada, **sin** share (el real no trae sharedaddy en artículos)
//! y **sin** entry-footer de categorías/etiquetas (bloqueado por D3 — las
//! categorías pendientes de la re-importación WXR, issue #155).
//!
//! Markup portado de /tmp/real-art.html y alineado con podcast.html (la
//! plantilla de detalle ya en paridad).

use axum_test::TestServer;
use skribo::config::AppConfig;
use skribo::db::Database;
use skribo::web::create_router;
use std::sync::Arc;
use tempfile::TempDir;

/// MiniJinja autoescapa `/` como `&#x2f;` dentro de atributos; normalizamos.
fn norm(body: &str) -> String {
    body.replace("&#x2f;", "/")
}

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
                "Sitio de prueba SSR",
                false,
                "general",
                None,
            ),
        ])
        .await
        .unwrap();
    settings.reload().await.unwrap();

    let router = create_router(db.clone(), config, settings).await.unwrap();
    let server = TestServer::new(router);
    (server, dir, db)
}

async fn ensure_series(db: &Database, slug: &str, series_type: &str, title: &str) -> i64 {
    sqlx::query("INSERT INTO series (slug, type, title, status) VALUES (?, ?, ?, 'published')")
        .bind(slug)
        .bind(series_type)
        .bind(title)
        .execute(&db.write_pool)
        .await
        .unwrap();
    sqlx::query_scalar("SELECT last_insert_rowid()")
        .fetch_one(&db.write_pool)
        .await
        .unwrap()
}

#[allow(clippy::too_many_arguments)]
async fn seed_article(
    db: &Database,
    series_id: i64,
    number: i32,
    slug: &str,
    title: &str,
    published_at: &str,
    image: Option<&str>,
) {
    sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, status, published_at, meta, featured_image_url) \
         VALUES (?, ?, 1, ?, ?, '', ?, ?, 'published', ?, '{}', ?)",
    )
    .bind(series_id)
    .bind(number)
    .bind(slug)
    .bind(title)
    .bind(format!("<p>{title}</p>"))
    .bind(format!("Resumen de {title}"))
    .bind(published_at)
    .bind(image)
    .execute(&db.write_pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn article_detail_parity_header_meta_thumbnail_navigation() {
    let (server, _dir, db) = create_test_server().await;
    let series = ensure_series(&db, "articulos-parity", "post", "Artículos").await;

    // Tres artículos cronológicos (number 0,1,2 = orden de publicación).
    seed_article(
        &db,
        series,
        0,
        "art-1",
        "Artículo Uno",
        "2026-01-01 10:00:00",
        None,
    )
    .await;
    seed_article(
        &db,
        series,
        1,
        "art-2",
        "Artículo Dos",
        "2026-01-02 10:00:00",
        Some("/wp-content/uploads/2026/01/art2.jpg"),
    )
    .await;
    seed_article(
        &db,
        series,
        2,
        "art-3",
        "Artículo Tres",
        "2026-01-03 10:00:00",
        None,
    )
    .await;

    // El del medio (art-2) tiene previo (art-1) y siguiente (art-3).
    let res = server.get("/articulos-parity/art-2/").await;
    res.assert_status_ok();
    let body = norm(&res.text());

    // Header paridad: h1.entry-title + views (el GET registra view → views>=1).
    assert!(
        body.contains("entry-title"),
        "falta h1.entry-title: {}",
        &body[..body.len().min(500)]
    );
    assert!(
        body.contains("Artículo Dos"),
        "falta el título del artículo"
    );
    assert!(body.contains("atareao-views"), "falta el contador de views");

    // entry-meta: posted-on con fecha ES (día de semana, no ISO cruda).
    assert!(
        body.contains("posted-on") && body.contains("entry-date"),
        "falta posted-on/entry-date"
    );
    assert!(
        body.contains("de enero de 2026"),
        "fecha ES ausente: {}",
        &body[..body.len().min(900)]
    );
    assert!(body.contains("author"), "falta el autor en entry-meta");

    // post-thumbnail: imagen destacada del artículo del medio.
    assert!(body.contains("post-thumbnail"), "falta la imagen destacada");
    assert!(
        body.contains("/wp-content/uploads/2026/01/art2.jpg"),
        "falta la URL de la imagen"
    );

    // post-navigation: Anterior/Siguiente con los títulos vecinos.
    assert!(body.contains("post-navigation"), "falta post-navigation");
    assert!(body.contains("Anterior:"), "falta el enlace Anterior");
    assert!(body.contains("Siguiente:"), "falta el enlace Siguiente");
    assert!(body.contains("Artículo Uno"), "falta el vecino anterior");
    assert!(body.contains("Artículo Tres"), "falta el vecino siguiente");
    assert!(
        body.contains("/articulos-parity/art-1/"),
        "enlace al anterior"
    );
    assert!(
        body.contains("/articulos-parity/art-3/"),
        "enlace al siguiente"
    );

    // Comentarios conservados.
    assert!(
        body.contains("comments-area") || body.contains("comment"),
        "deben conservarse los comentarios"
    );

    // Sin player (el artículo no lleva audio) y sin breadcrumb de serie/
    // episodio (el real del artículo no los trae).
    assert!(
        !body.contains("atareao-podcast-player"),
        "no debe haver player de podcast"
    );
    assert!(
        !body.contains("episode-series"),
        "no debe haver breadcrumb episode-series"
    );
}

#[tokio::test]
async fn article_detail_single_post_omits_navigation_and_thumbnail() {
    let (server, _dir, db) = create_test_server().await;
    let series = ensure_series(&db, "articulos-solo", "post", "Artículos").await;

    // Un único artículo sin imagen → sin prev/next ni post-thumbnail.
    seed_article(
        &db,
        series,
        0,
        "solo",
        "Artículo Solo",
        "2026-02-01 10:00:00",
        None,
    )
    .await;

    let res = server.get("/articulos-solo/solo/").await;
    res.assert_status_ok();
    let body = norm(&res.text());

    assert!(body.contains("entry-title"), "falta el título");
    assert!(
        !body.contains("post-navigation"),
        "sin vecinos no deve haver post-navigation"
    );
    assert!(
        !body.contains("post-thumbnail"),
        "sin imagen destacada no deve haver post-thumbnail"
    );
    assert!(
        !body.contains("atareao-podcast-player"),
        "el artículo no lleva player"
    );
}
