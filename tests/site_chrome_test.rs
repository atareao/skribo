//! Paridad del chrome del sitio con el **real** de atareao.es (fase 3, #146):
//! tema oscuro por defecto + toggle (`data-theme` + cookie/localStorage
//! `atareao-theme`), nav real (buscador → /search/ + iconos + Podcast/Blog/
//! Contactar/Quién soy), footer 3 columnas reales (legal CC BY + Escucha +
//! Sígueme), home (hero + CTAs + «Lo último...») y ruta `/feed/`.
//! Tools y Tutoriales siguen fuera hasta que existan las secciones (#147).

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
            ("general.author_name", "Lorenzo", false, "general", None),
            ("general.posts_per_page", "10", false, "general", None),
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
    slug: &str,
    title: &str,
    published_at: &str,
    featured_image_url: Option<&str>,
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
    .bind(featured_image_url)
    .execute(&db.write_pool)
    .await
    .unwrap();
}

// ── Tema oscuro por defecto + toggle ────────────────────────────────────────

#[tokio::test]
async fn todas_las_paginas_llevan_tema_oscuro_por_defecto_y_toggle() {
    let (server, _dir, _db) = create_test_server().await;
    for path in ["/", "/podcast/", "/pagina-inexistente/"] {
        let res = server.get(path).await;
        let body = norm(&res.text());
        // <html data-theme="dark"> + script pre-paint que resuelve la
        // preferencia guardada (cookie → localStorage → dark).
        assert!(
            body.contains("<html lang=\"es\" data-theme=\"dark\">"),
            "{path}: falta data-theme=\"dark\" en <html>"
        );
        assert!(
            body.contains("atareao-theme"),
            "{path}: falta script de resolución de tema (atareao-theme)"
        );
        assert!(
            body.contains("theme-toggle"),
            "{path}: falta botón de toggle de tema"
        );
        // El chrome de siempre sigue.
        assert!(
            body.contains("/static/css/site.css"),
            "{path}: falta stylesheet del chrome"
        );
    }
}

// ── Nav real ─────────────────────────────────────────────────────────────────

#[tokio::test]
async fn nav_real_con_buscador_items_oficiales_y_sin_muertos() {
    let (server, _dir, _db) = create_test_server().await;
    for path in ["/", "/podcast/"] {
        let res = server.get(path).await;
        let body = norm(&res.text());
        let nav_start = body.find("<nav").expect("falta <nav");
        let nav_end = body.find("</nav>").expect("falta </nav>");
        let nav = &body[nav_start..nav_end];
        for item in ["/podcast/", "/blog/", "/contactar/", "/quien-soy/"] {
            assert!(
                nav.contains(&format!("href=\"{item}\"")),
                "{path}: falta enlace de nav {item}"
            );
        }
        // Iconos SVG en los items (paridad real).
        assert!(nav.contains("<svg"), "{path}: el nav no lleva iconos SVG");
        // Buscador → /search/ con input name="q".
        assert!(
            nav.contains("action=\"/search/\""),
            "{path}: falta form de búsqueda a /search/"
        );
        assert!(nav.contains("name=\"q\""), "{path}: falta input name=\"q\"");
        // Tools y Tutoriales: fuera hasta que existan (#147).
        assert!(
            !body.contains("/tutoriales/"),
            "{path}: Tutoriales no debe estar (404, #147)"
        );
        assert!(
            !body.contains("/tools/"),
            "{path}: Tools no debe estar (404, #147)"
        );
    }
    // Aplicaciones sale del nav (sigue siendo CTA de home): en /podcast/ no
    // debe aparecer en ningún sitio del chrome.
    let res = server.get("/podcast/").await;
    let body = norm(&res.text());
    assert!(
        !body.contains("/aplicaciones/"),
        "/podcast/: Aplicaciones no debe estar en el nav ni en el pie"
    );
}

// ── Footer real ──────────────────────────────────────────────────────────────

#[tokio::test]
async fn footer_columnas_legales_escucha_y_sigueme_reales() {
    let (server, _dir, _db) = create_test_server().await;
    let res = server.get("/podcast/").await;
    let body = norm(&res.text());
    // Columna legal: CC BY + copyright + autoría + LinkedIn.
    assert!(
        body.contains("creativecommons.org/licenses/by/4.0/"),
        "falta enlace CC BY"
    );
    assert!(
        body.contains("2010") && body.contains("2026"),
        "falta copyright 2010-2026"
    );
    assert!(
        body.contains("lorenzocarbonell.com"),
        "falta autoría lorenzocarbonell.com"
    );
    assert!(
        body.contains("linkedin.com/in/lorenzocarbonell"),
        "falta LinkedIn"
    );
    // Columna Escucha: plataformas del podcast.
    assert!(body.contains("Escucha"), "falta columna Escucha");
    for url in [
        "anchor.fm/s/5a5b39c/podcast/rss",
        "youtube.com/channel/UCP8dTCaLNJFxfklb_GNqe6A",
        "ivoox.com",
        "open.spotify.com/show/2v0fC8PyeeUTQDD67I0mKW",
        "itunes.apple.com",
    ] {
        assert!(body.contains(url), "falta enlace Escucha {url}");
    }
    // Columna Sígueme: canales reales (RSS del sitio → /feed/).
    assert!(body.contains("Sígueme"), "falta columna Sígueme");
    for url in [
        "/feed/",
        "t.me/atareao_con_linux",
        "twitter.com/intent/follow?screen_name=atareao",
        "mastodon.social/@atareao",
        "github.com/atareao",
    ] {
        assert!(body.contains(url), "falta enlace Sígueme {url}");
    }
    // El pie viejo (columna Enlaces con los 5 items de nav) desaparece.
    assert!(
        !body.contains(">Enlaces<"),
        "el pie no debe llevar la columna Enlaces vieja"
    );
}

// ── Home real ────────────────────────────────────────────────────────────────

#[tokio::test]
async fn home_hero_ctas_y_lo_ultimo_sin_fechas_iso() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        "ep-viejo",
        "Episodio Viejo",
        "2026-12-01 10:00:00",
        None,
    )
    .await;
    seed_episode(
        &db,
        sid,
        2,
        "ep-medio",
        "Episodio Medio",
        "2026-12-15 10:00:00",
        Some("/wp-content/uploads/2026/12/thumb-150x150.jpg"),
    )
    .await;
    seed_episode(
        &db,
        sid,
        3,
        "ep-nuevo",
        "Episodio Nuevo",
        "2026-12-28 10:00:00",
        None,
    )
    .await;

    let res = server.get("/").await;
    res.assert_status_ok();
    let body = norm(&res.text());
    // Hero: h1 + intro de settings.
    assert!(body.contains("<h1"), "falta h1");
    assert!(body.contains("Skribo Test"), "falta el nombre del sitio");
    assert!(
        body.contains("Sitio de prueba SSR"),
        "falta la intro (site_description)"
    );
    // CTAs: Podcast y Aplicaciones (Tutoriales fuera, #147).
    assert!(body.contains("href=\"/podcast/\""), "falta CTA Podcast");
    assert!(
        body.contains("href=\"/aplicaciones/\""),
        "falta CTA Aplicaciones"
    );
    // «Lo último...»: las 2 más recientes como tarjetas, la vieja fuera.
    assert!(body.contains("Lo último"), "falta sección Lo último");
    assert!(body.contains("Episodio Nuevo"), "falta la más reciente");
    assert!(
        body.contains("Episodio Medio"),
        "falta la segunda más reciente"
    );
    assert!(
        !body.contains("Episodio Viejo"),
        "Lo último solo muestra las 2 más recientes"
    );
    assert!(
        body.contains("podcast-card"),
        "Lo último usa tarjetas podcast-card"
    );
    // Markup real podcast-archive-layout (paridad con /blog/ y el real), no el
    // markup propio podcast-card-thumb/podcast-card-body.
    assert!(
        body.contains("podcast-archive-layout"),
        "Lo último usa el layout real podcast-archive-layout"
    );
    assert!(
        body.contains("entry-title"),
        "el título de la card es entry-title (h2 real)"
    );
    assert!(
        body.contains("podcast-date"),
        "la fecha de la card es podcast-date (real)"
    );
    assert!(
        !body.contains("podcast-card-thumb"),
        "sin el markup propio podcast-card-thumb"
    );
    assert!(
        !body.contains("podcast-card-body"),
        "sin el markup propio podcast-card-body"
    );
    // Fecha formateada en español (no ISO visible).
    assert!(
        body.contains("de diciembre de 2026"),
        "falta fecha formateada en español"
    );
    assert!(
        !body.contains(">2026-"),
        "no debe mostrarse fecha ISO 8601 como texto visible"
    );
}

// ── /feed/ ───────────────────────────────────────────────────────────────────

#[tokio::test]
async fn feed_route_sirve_el_mismo_rss_que_feed_xml() {
    let (server, _dir, _db) = create_test_server().await;
    let res = server.get("/feed/").await;
    res.assert_status_ok();
    let res_xml = server.get("/feed.xml").await;
    res_xml.assert_status_ok();
    assert_eq!(
        res.text(),
        res_xml.text(),
        "/feed/ debe servir el mismo RSS que /feed.xml"
    );
}

// ── Assets del chrome ────────────────────────────────────────────────────────

#[tokio::test]
async fn chrome_css_y_toggle_js_sirven() {
    let (server, _dir, _db) = create_test_server().await;
    let res_css = server.get("/static/css/site.css").await;
    res_css.assert_status_ok();
    let res_js = server.get("/static/js/public.js").await;
    let js = res_js.text();
    assert!(
        js.contains("nav-theme-toggle"),
        "public.js debe traer el toggle de tema"
    );
    assert!(
        js.contains("atareao-theme"),
        "public.js debe traer la lógica del toggle de tema"
    );
}

/// Paridad atareao.es /quien-soy: site.css debe traer el card de las páginas
/// de contenido (.page-detail, mismo tratamiento que .podcast-single) + el
/// intro de /quien-soy con la primera imagen (foto de Lorenzo) 400x400
/// flotada a la izquierda y el texto a su derecha (.page-quien-soy).
#[tokio::test]
async fn site_css_trae_card_de_paginas_e_intro_quien_soy() {
    let (server, _dir, _db) = create_test_server().await;
    let res_css = server.get("/static/css/site.css").await;
    res_css.assert_status_ok();
    let css = res_css.text();
    assert!(
        css.contains(".page-detail"),
        "site.css debe definir el card de .page-detail"
    );
    assert!(
        css.contains(".page-quien-soy"),
        "site.css debe acotar el intro flotado a .page-quien-soy"
    );
    assert!(
        css.contains("400px"),
        "site.css debe fijar la 1ª imagen de /quien-soy a 400px"
    );
}

/// #166: los assets estáticos (/static/*) deben llevar cabeceras de caché
/// revalidable (ETag + Cache-Control: no-cache) para que el navegador no
/// retenga CSS/JS rancio tras un deploy; If-None-Match → 304.
#[tokio::test]
async fn static_assets_llevan_cache_revalidable_y_304() {
    let (server, _dir, _db) = create_test_server().await;

    let res = server.get("/static/css/site.css").await;
    res.assert_status_ok();
    let headers = res.headers();
    let cc = headers
        .get("cache-control")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert!(
        cc.contains("no-cache"),
        "static debe revalidar (Cache-Control: no-cache): {cc:?}"
    );
    assert_eq!(
        headers
            .get("x-content-type-options")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default(),
        "nosniff"
    );
    let etag = headers
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert!(!etag.is_empty(), "static debe llevar ETag");

    // If-None-Match con el ETag → 304 (cuerpo vacío).
    let res2 = server
        .get("/static/css/site.css")
        .add_header("If-None-Match", etag.as_str())
        .await;
    assert_eq!(res2.status_code(), 304, "If-None-Match → 304");
    assert!(res2.text().is_empty(), "304 sin cuerpo");
}
