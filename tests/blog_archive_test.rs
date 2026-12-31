//! Paridad del archive `/blog/` con el **real** de atareao.es (D1=1b).
//!
//! El `/blog/` real es un archive de **todos los posts** (cross-serie:
//! podcasts + artículos + software + shows), orden desc por fecha, ~6 por
//! página, con paginación numerada estilo WordPress y cards `posts-grid`
//! (`article.podcast-card` sin player ni overlay de nº: thumb + título +
//! fecha con día de semana + descripción). Cabecera `page-header` con
//! «Blog — N entradas».
//!
//! Markup y CSS portados del theme real (atareao-theme v1.30.0), capturados
//! en /tmp/real-blog.html y /tmp/real-blog200.html.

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
async fn seed_episode(
    db: &Database,
    series_id: i64,
    number: i32,
    season: i32,
    slug: &str,
    title: &str,
    published_at: &str,
) {
    sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, status, published_at, meta) \
         VALUES (?, ?, ?, ?, ?, '', ?, ?, 'published', ?, '{}')",
    )
    .bind(series_id)
    .bind(number)
    .bind(season)
    .bind(slug)
    .bind(title)
    .bind(format!("<p>{title}</p>"))
    .bind(format!("Resumen de {title}"))
    .bind(published_at)
    .execute(&db.write_pool)
    .await
    .unwrap();
}

/// Cuenta las cards (`data-url`) del archive.
fn count_cards(body: &str) -> usize {
    body.matches("data-url=").count()
}

#[tokio::test]
async fn blog_archive_lists_posts_from_all_series() {
    let (server, _dir, db) = create_test_server().await;

    let podcast = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    let blog = ensure_series(&db, "articulos", "post", "Artículos").await;
    let software = ensure_series(&db, "software", "show", "Software").await;

    // Fechas distintas → orden DESC determinista (software > blog > podcast).
    seed_episode(
        &db,
        podcast,
        1,
        1,
        "ep-podcast",
        "Episodio Podcast",
        "2026-01-01 10:00:00",
    )
    .await;
    seed_episode(
        &db,
        blog,
        1,
        1,
        "ep-blog",
        "Artículo Blog",
        "2026-01-02 10:00:00",
    )
    .await;
    seed_episode(
        &db,
        software,
        1,
        1,
        "ep-software",
        "Pieza Software",
        "2026-01-03 10:00:00",
    )
    .await;

    let res = server.get("/blog/").await;
    res.assert_status_ok();
    let body = norm(&res.text());

    // Grid de cards (markup real posts-grid / podcast-card).
    assert!(
        body.contains("posts-grid"),
        "debe haver posts-grid: {}",
        &body[..body.len().min(400)]
    );
    assert!(
        body.contains("podcast-card"),
        "debe haver cards podcast-card"
    );
    // Cross-serie: enlaces a las tres series (/{serie}/{slug}/).
    assert!(
        body.contains("/podcast/ep-podcast/"),
        "falta enlace a podcast"
    );
    assert!(
        body.contains("/articulos/ep-blog/"),
        "falta enlace a artículo blog"
    );
    assert!(
        body.contains("/software/ep-software/"),
        "falta enlace a software/show"
    );
    // 3 cards (una por episodio publicado).
    assert_eq!(count_cards(&body), 3, "deben listarse los 3 posts");
    // Cabecera real: «Blog» + recuento de entradas.
    assert!(
        body.contains("page-title") && body.contains("Blog"),
        "falta cabecera Blog"
    );
    assert!(
        body.contains("3 entradas"),
        "falta el recuento de entradas: {}",
        &body[..body.len().min(600)]
    );
    // Fecha legible en español (no ISO cruda) en las cards.
    assert!(
        body.contains("de enero de 2026"),
        "fecha ES ausente: {}",
        &body[..body.len().min(800)]
    );
    assert!(
        !body.contains("2026-01-03T10:00:00"),
        "no debe colar la fecha ISO cruda"
    );
}

#[tokio::test]
async fn blog_archive_paginates_six_per_page() {
    let (server, _dir, db) = create_test_server().await;
    let blog = ensure_series(&db, "articulos", "post", "Artículos").await;

    // 8 artículos publicados → pág 1 = 6, pág 2 = 2.
    for i in 0..8 {
        seed_episode(
            &db,
            blog,
            i,
            1,
            &format!("art-{i}"),
            &format!("Artículo {i}"),
            &format!("2026-02-0{} 10:00:00", i + 1),
        )
        .await;
    }

    let p1 = server.get("/blog/").await;
    p1.assert_status_ok();
    let body1 = norm(&p1.text());
    assert_eq!(count_cards(&body1), 6, "pág 1 debe levar 6 cards");
    assert!(
        body1.contains("/blog/page/2/"),
        "debe haver paginación a la pág 2"
    );
    assert!(body1.contains("8 entradas"), "recuento total 8");

    let p2 = server.get("/blog/page/2/").await;
    p2.assert_status_ok();
    let body2 = norm(&p2.text());
    assert_eq!(
        count_cards(&body2),
        2,
        "pág 2 deve levar las 2 cards restantes"
    );
    // Los dos páginas muestran posts distintos (orden desc por fecha).
    assert!(
        body2.contains("/articulos/art-0/"),
        "pág 2 leva los más viejos"
    );
}

#[tokio::test]
async fn blog_archive_excludes_drafts_and_unpublished_series() {
    let (server, _dir, db) = create_test_server().await;
    let blog = ensure_series(&db, "articulos", "post", "Artículos").await;
    let draft_series = ensure_series(&db, "borrador", "post", "Borrador").await;
    // Serie no publicada.
    sqlx::query("UPDATE series SET status='draft' WHERE id=?")
        .bind(draft_series)
        .execute(&db.write_pool)
        .await
        .unwrap();

    seed_episode(&db, blog, 1, 1, "pub", "Publicado", "2026-03-01 10:00:00").await;
    seed_episode(
        &db,
        draft_series,
        1,
        1,
        "oculto",
        "De serie borrador",
        "2026-03-02 10:00:00",
    )
    .await;
    // Episodio borrador en serie publicada.
    sqlx::query("INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, status, published_at, meta) VALUES (?, 2, 1, 'draft-ep', 'Borrador', '', '<p>x</p>', '', 'draft', '2026-03-03 10:00:00', '{}')")
        .bind(blog)
        .execute(&db.write_pool)
        .await
        .unwrap();

    let res = server.get("/blog/").await;
    res.assert_status_ok();
    let body = norm(&res.text());
    assert!(body.contains("/articulos/pub/"), "debe levar el publicado");
    assert!(
        !body.contains("/borrador/oculto/"),
        "no debe levar posts de series no publicadas"
    );
    assert!(
        !body.contains("/articulos/draft-ep/"),
        "no debe levar episodios borrador"
    );
    assert!(
        body.contains("1 entradas"),
        "solo cuenta el publicado: {}",
        &body[..body.len().min(400)]
    );
}
