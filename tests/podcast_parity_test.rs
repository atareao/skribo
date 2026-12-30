//! Paridad visual del podcast con atareao.es (referencia: wprs atareao-theme).
//!
//! Listado /podcast/: grid de tarjetas (1/2/3 columnas), título-enlace, fecha
//! formateada en español ("7 de diciembre de 2026"), extracto + "Escuchar",
//! paginación numerada estilo WP (10 por página) con URLs /podcast/page/{n}/.
//! Detalle /podcast/<slug>/: h1 + línea `podcast-meta` (Temporada · Episodio
//! · Duración) + navegación "Episodio anterior/siguiente". Las demás series no
//! cambian.

use axum_test::TestServer;
use skribo::config::AppConfig;
use skribo::db::Database;
use skribo::web::create_router;
use std::sync::Arc;
use tempfile::TempDir;

/// MiniJinja autoescapa `/` como `&#x2f;` dentro de atributos (el navegador
/// lo decodifica); normalizamos para asserciones legibles.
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

async fn seed_episode(
    db: &Database,
    series_id: i64,
    number: i32,
    slug: &str,
    title: &str,
    published_at: &str,
    meta: &str,
) {
    sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, status, published_at, meta) \
         VALUES (?, ?, 1, ?, ?, '', ?, ?, 'published', ?, ?)",
    )
    .bind(series_id)
    .bind(number)
    .bind(slug)
    .bind(title)
    .bind(format!("<p>{title}</p>"))
    .bind(format!("Resumen de {title}"))
    .bind(published_at)
    .bind(meta)
    .execute(&db.write_pool)
    .await
    .unwrap();
}

// ── listado /podcast/ ───────────────────────────────────────────────────────

#[tokio::test]
async fn listado_podcast_usa_grid_tarjetas_con_escuchar_y_fechas_formateadas() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        "ep-uno",
        "Episodio Uno",
        "2026-12-07 10:00:00",
        "{}",
    )
    .await;
    seed_episode(
        &db,
        sid,
        2,
        "ep-dos",
        "Episodio Dos",
        "2026-01-07 09:00:00",
        "{}",
    )
    .await;

    let res = server.get("/podcast/").await;
    res.assert_status_ok();
    let body = norm(&res.text());
    assert!(
        body.contains("podcast-grid"),
        "falta el grid de tarjetas del podcast"
    );
    assert!(body.contains("podcast-card-title"));
    assert!(body.contains("Escuchar"), "falta el enlace «Escuchar»");
    assert!(
        body.contains("7 de diciembre de 2026"),
        "fecha legible estilo referencia (día sin cero)"
    );
    assert!(body.contains("7 de enero de 2026"));
    assert!(body.contains("href=\"/podcast/ep-uno/\""));
    assert!(
        body.contains("Resumen de Episodio Uno"),
        "el extracto debe aparecer en la tarjeta"
    );
    assert!(
        body.contains("datetime=\"2026-12-07"),
        "atributo datetime ISO"
    );
    // Sin agrupación por temporadas ni lista antigua en series podcast.
    assert!(!body.contains("season-group"));
    assert!(!body.contains("episode-list"));
}

#[tokio::test]
async fn listado_podcast_paginacion_numerada_estilo_referencia() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    for n in 1..=12 {
        seed_episode(
            &db,
            sid,
            n,
            &format!("ep-{n}"),
            &format!("Episodio {n}"),
            "2026-06-01 10:00:00",
            "{}",
        )
        .await;
    }

    let body = norm(&server.get("/podcast/").await.assert_status_ok().text());
    assert!(body.contains("aria-label=\"Pagination\""));
    assert!(body.contains("page-numbers current"));
    assert!(body.contains("href=\"/podcast/page/2/\""));
    assert!(body.contains("Next Page"));
    assert_eq!(
        body.matches("podcast-card-title").count(),
        10,
        "10 episodios por página como la referencia"
    );

    let body2 = norm(
        &server
            .get("/podcast/?page=2")
            .await
            .assert_status_ok()
            .text(),
    );
    assert!(body2.contains("href=\"/podcast/\""));
    assert!(body2.contains("Previous Page"));
    assert_eq!(body2.matches("podcast-card-title").count(), 2);
    let idx = body2.find("page-numbers current").unwrap();
    assert!(
        body2[idx..idx + 60].contains(">2<"),
        "la página actual debe ser la 2"
    );
}

#[tokio::test]
async fn paginacion_podcast_muestra_puntos_entre_ventanas() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    for n in 1..=100 {
        seed_episode(
            &db,
            sid,
            n,
            &format!("ep-{n}"),
            &format!("Episodio {n}"),
            "2026-06-01 10:00:00",
            "{}",
        )
        .await;
    }

    // 100 episodios → 10 páginas; en la 5: [1] … [3..7] … [10]
    let body = server
        .get("/podcast/?page=5")
        .await
        .assert_status_ok()
        .text();
    assert_eq!(body.matches("page-numbers dots").count(), 2);
    for n in [3, 4, 6, 7] {
        assert!(
            body.contains(&format!(">{n}</a>")),
            "falta el número de página {n} en la ventana"
        );
    }
    assert!(body.contains(">1</a>"), "falta la primera página");
    assert!(body.contains(">10</a>"), "falta la última página");
    assert!(body.contains("current\">5<"), "la actual es la 5");
}

// ── detalle /podcast/<slug>/ ────────────────────────────────────────────────

#[tokio::test]
async fn detalle_podcast_muestra_meta_y_nav_anterior_siguiente() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        "ep-uno",
        "Episodio Uno",
        "2026-11-19 10:00:00",
        "{}",
    )
    .await;
    seed_episode(
        &db,
        sid,
        2,
        "ep-dos",
        "Episodio Dos",
        "2026-11-23 10:00:00",
        "{}",
    )
    .await;
    seed_episode(
        &db,
        sid,
        3,
        "ep-tres",
        "Episodio Tres",
        "2026-11-26 10:00:00",
        "{}",
    )
    .await;

    let body = norm(
        &server
            .get("/podcast/ep-dos/")
            .await
            .assert_status_ok()
            .text(),
    );
    assert!(body.contains("podcast-meta"));
    assert!(
        body.contains("Temporada 1 · Episodio 2"),
        "línea meta con temporada y episodio"
    );
    assert!(body.contains("Episodio anterior"));
    assert!(body.contains("href=\"/podcast/ep-uno/\" rel=\"prev\""));
    assert!(body.contains("Episodio siguiente"));
    assert!(body.contains("href=\"/podcast/ep-tres/\" rel=\"next\""));
    assert!(body.contains("<h1"), "el detalle mantiene el h1");
    assert!(
        !body.contains("episode-date"),
        "la fecha ISO cruda desaparece del detalle"
    );

    let first = norm(
        &server
            .get("/podcast/ep-uno/")
            .await
            .assert_status_ok()
            .text(),
    );
    assert!(
        !first.contains("Episodio anterior"),
        "el primer episodio no tiene anterior"
    );
    assert!(first.contains("Episodio siguiente"));

    let last = norm(
        &server
            .get("/podcast/ep-tres/")
            .await
            .assert_status_ok()
            .text(),
    );
    assert!(last.contains("Episodio anterior"));
    assert!(!last.contains("Episodio siguiente"));
}

#[tokio::test]
async fn nav_vecinos_sigue_fechas_de_publicacion_no_numeros() {
    // Patrón real de producción: numeración y fechas no coinciden (episodio
    // #819 publicado después del #859). La referencia (WP) navega por fecha:
    // anterior = más antiguo, siguiente = más reciente.
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        "ep-a",
        "Episodio A",
        "2026-11-25 10:00:00",
        "{}",
    )
    .await;
    seed_episode(
        &db,
        sid,
        2,
        "ep-b",
        "Episodio B",
        "2026-11-20 10:00:00",
        "{}",
    )
    .await;
    seed_episode(
        &db,
        sid,
        3,
        "ep-c",
        "Episodio C",
        "2026-11-22 10:00:00",
        "{}",
    )
    .await;

    // ep-b (fecha 11-20): es la más antigua → sin anterior; siguiente = ep-c.
    let body = norm(&server.get("/podcast/ep-b/").await.assert_status_ok().text());
    assert!(
        !body.contains("Episodio anterior"),
        "ep-b es la más antigua por fecha, aunque no la menor por número: {body}"
    );
    assert!(body.contains("href=\"/podcast/ep-c/\" rel=\"next\""));

    // ep-a (fecha 11-25): la más reciente → anterior = ep-c (11-22), sin siguiente.
    let body_a = norm(&server.get("/podcast/ep-a/").await.assert_status_ok().text());
    assert!(body_a.contains("href=\"/podcast/ep-c/\" rel=\"prev\""));
    assert!(!body_a.contains("Episodio siguiente"));

    // ep-c (fecha 11-22): anterior = ep-b (11-20), siguiente = ep-a (11-25).
    let body_c = norm(&server.get("/podcast/ep-c/").await.assert_status_ok().text());
    assert!(body_c.contains("href=\"/podcast/ep-b/\" rel=\"prev\""));
    assert!(body_c.contains("href=\"/podcast/ep-a/\" rel=\"next\""));
}

#[tokio::test]
async fn detalle_podcast_meta_incluye_duracion_formateada() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        "ep-con-audio",
        "Episodio Con Audio",
        "2026-11-19 10:00:00",
        r#"{"audio":{"url":"https://example.com/a.mp3","duration":3725},"video":null,"software":null,"gist_id":null,"toc":[],"custom":{}}"#,
    )
    .await;
    seed_episode(
        &db,
        sid,
        2,
        "ep-sin-audio",
        "Episodio Sin Audio",
        "2026-11-20 10:00:00",
        "{}",
    )
    .await;

    let body = server
        .get("/podcast/ep-con-audio/")
        .await
        .assert_status_ok()
        .text();
    assert!(
        body.contains("Duración: 1:02:05"),
        "3725 s → 1:02:05 en la línea meta"
    );

    let body2 = server
        .get("/podcast/ep-sin-audio/")
        .await
        .assert_status_ok()
        .text();
    assert!(
        !body2.contains("Duración:"),
        "sin audio no se muestra duración"
    );
}

// ── el resto de series no cambia ────────────────────────────────────────────

#[tokio::test]
async fn series_show_conserva_su_marcaje_actual() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "programas", "show", "Programas").await;
    seed_episode(
        &db,
        sid,
        1,
        "cap-uno",
        "Capítulo Uno",
        "2026-11-19 10:00:00",
        "{}",
    )
    .await;
    seed_episode(
        &db,
        sid,
        2,
        "cap-dos",
        "Capítulo Dos",
        "2026-11-20 10:00:00",
        "{}",
    )
    .await;

    let body = server.get("/programas/").await.assert_status_ok().text();
    assert!(
        body.contains("episode-list"),
        "las series show siguen con la lista por temporadas"
    );
    assert!(!body.contains("podcast-grid"));

    let det = server
        .get("/programas/cap-uno/")
        .await
        .assert_status_ok()
        .text();
    assert!(!det.contains("podcast-meta"));
    assert!(!det.contains("podcast-navigation"));
}

// ── Fase 2: ruta /page/N/, fechas en español, imagen destacada ─────────────

#[tokio::test]
async fn page_ruta_wp_pagina_con_canonical_y_enlaces_a_la_base() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    // 12 episodios con fecha distinta → orden DESC: ep-12 … ep-01.
    for i in 1..=12 {
        seed_episode(
            &db,
            sid,
            i,
            &format!("ep-{i:02}"),
            &format!("Episodio {i}"),
            &format!("2026-12-{i:02} 10:00:00"),
            "{}",
        )
        .await;
    }

    // Página 1: la paginación enlaza /page/2/; la página 1 enlaza la base.
    let body = norm(&server.get("/podcast/").await.text());
    assert!(body.contains("href=\"/podcast/page/2/\""), "{body}");
    assert!(
        !body.contains("page/1/"),
        "la página 1 debe enlazar la base de la serie: {body}"
    );

    // /podcast/page/2/: episodios 11-12 del DESC (ep-02, ep-01) + canonical propio.
    let res2 = server.get("/podcast/page/2/").await;
    res2.assert_status_ok();
    let body2 = norm(&res2.text());
    assert!(body2.contains("href=\"/podcast/ep-02/\""), "{body2}");
    assert!(body2.contains("href=\"/podcast/ep-01/\""), "{body2}");
    assert!(
        body2.contains("rel=\"canonical\" href=\"https://skribo.example/podcast/page/2/\""),
        "canonical debe ser propio de la página: {body2}"
    );
    assert!(
        body2.contains("href=\"/podcast/\""),
        "enlace a página 1 → base: {body2}"
    );

    // /podcast/page/1/: canonical = base de la serie (no duplicar /page/1/).
    let res3 = server.get("/podcast/page/1/").await;
    res3.assert_status_ok();
    let body3 = norm(&res3.text());
    assert!(
        body3.contains("rel=\"canonical\" href=\"https://skribo.example/podcast/\""),
        "{body3}"
    );

    // ?page=N legacy sigue funcionando (retrocompatibilidad).
    let res4 = server.get("/podcast/?page=2").await;
    res4.assert_status_ok();
    assert!(norm(&res4.text()).contains("href=\"/podcast/ep-01/\""));
}

#[tokio::test]
async fn page_ruta_serie_desconocida_o_numero_invalido_da_404() {
    let (server, _dir, db) = create_test_server().await;
    ensure_series(&db, "podcast", "podcast", "Podcast").await;
    let res_a = server.get("/sin-serie/page/2/").await;
    res_a.assert_status(axum::http::StatusCode::NOT_FOUND);
    let res_b = server.get("/podcast/page/abc/").await;
    res_b.assert_status(axum::http::StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn imagen_destacada_en_grid_y_detalle_con_og_image() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        "ep-uno",
        "Episodio Uno",
        "2026-12-07 10:00:00",
        "{}",
    )
    .await;
    sqlx::query(
        "UPDATE episodes SET featured_image_url = '/wp-content/uploads/2026/12/e855_sqr-1200x1200.jpg' \
         WHERE slug = 'ep-uno'",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let grid = norm(&server.get("/podcast/").await.text());
    assert!(
        grid.contains("src=\"/wp-content/uploads/2026/12/e855_sqr-1200x1200.jpg\""),
        "tarjeta con figura: {grid}"
    );

    let det = norm(&server.get("/podcast/ep-uno/").await.text());
    assert!(
        det.contains("src=\"/wp-content/uploads/2026/12/e855_sqr-1200x1200.jpg\""),
        "detalle con figura: {det}"
    );
    assert!(
        det.contains(
            "content=\"https://skribo.example/wp-content/uploads/2026/12/e855_sqr-1200x1200.jpg\""
        ),
        "og:image absoluto: {det}"
    );
}
