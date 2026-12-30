//! Paridad del chrome del sitio con atareao.es: cabecera sticky con nav
//! principal (7 items) y pie en 3 columnas (título, Enlaces, Sígueme con
//! sociales + copyright CC BY 4.0) en TODAS las páginas públicas (base.html).
//! CSS/JS del chrome: /static/css/site.css + /static/js/public.js.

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

#[tokio::test]
async fn todas_las_paginas_llevan_nav_y_footer_atareao() {
    let (server, _dir, _db) = create_test_server().await;
    // Home, serie inexistente (404 sin sembrar) y página inválida: el chrome
    // va en todas (base.html).
    for path in ["/", "/podcast/", "/pagina-inexistente/"] {
        let res = server.get(path).await;
        let body = norm(&res.text());
        assert!(body.contains("menu-toggle"), "{path}: falta hamburguesa");
        for item in [
            "/blog/",
            "/podcast/",
            "/aplicaciones/",
            "/contactar/",
            "/quien-soy/",
        ] {
            assert!(
                body.contains(&format!("href=\"{item}\"")),
                "{path}: falta enlace de nav {item}"
            );
        }
        // Links muertos fuera del menú (dan 404: no existen ni en skribo ni en
        // la BD de producción; decidir usuario 2026-12-30).
        assert!(
            !body.contains("/tutoriales/"),
            "{path}: Tutoriales no debe estar en el menú (404)"
        );
        assert!(
            !body.contains("/tools/"),
            "{path}: Tools no debe estar en el menú (404)"
        );
        assert!(body.contains("Enlaces"), "{path}: falta pie Enlaces");
        assert!(body.contains("Sígueme"), "{path}: falta pie Sígueme");
        assert!(body.contains("CC BY 4.0"), "{path}: falta copyright");
        assert!(
            body.contains("Lorenzo Carbonell"),
            "{path}: falta autoría del copyright"
        );
        assert!(
            body.contains("mastodon.social/@atareao"),
            "{path}: falta enlace social"
        );
        assert!(
            body.contains("/static/css/site.css"),
            "{path}: falta stylesheet del chrome"
        );
    }
}

#[tokio::test]
async fn chrome_css_y_toggle_js_sirven() {
    let (server, _dir, _db) = create_test_server().await;
    let res_css = server.get("/static/css/site.css").await;
    res_css.assert_status_ok();
    let res_js = server.get("/static/js/public.js").await;
    assert!(
        res_js.text().contains("menu-toggle"),
        "public.js debe traer el toggle"
    );
}
