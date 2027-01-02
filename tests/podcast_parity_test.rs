//! Paridad del listado podcast con el **real** de atareao.es (fase 3, #146).
//!
//! Listado /podcast/: temporadas (la más reciente por defecto, `?season=N`),
//! 50 episodios por página, orden número DESC, canonical fijo en la base
//! (propio en `/page/N/`), nav de temporadas (dropdown + prev/next + recuento)
//! y tarjetas reales `article.podcast-card` (thumb 150 + overlay nº + fecha
//! con día de semana + toggle-player inline). URLs legacy de paginación plana
//! (`/page/N/` sin season, `?page=N`) → 301 a la base. El detalle de episodio
//! y las series no-podcast no cambian en esta fase (sus tests se conservan).
//!
//! Markup y CSS portados del theme real (atareao-theme v1.30.0), capturados
//! en /tmp/real-podcast-list.html y /tmp/real-t8-page2.html.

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

#[allow(clippy::too_many_arguments)]
async fn seed_episode(
    db: &Database,
    series_id: i64,
    number: i32,
    season: i32,
    slug: &str,
    title: &str,
    published_at: &str,
    meta: &str,
    featured_image_url: Option<&str>,
) {
    sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, status, published_at, meta, featured_image_url) \
         VALUES (?, ?, ?, ?, ?, '', ?, ?, 'published', ?, ?, ?)",
    )
    .bind(series_id)
    .bind(number)
    .bind(season)
    .bind(slug)
    .bind(title)
    .bind(format!("<p>{title}</p>"))
    .bind(format!("Resumen de {title}"))
    .bind(published_at)
    .bind(meta)
    .bind(featured_image_url)
    .execute(&db.write_pool)
    .await
    .unwrap();
}

/// Siembra `count` episodios consecutivos (numbers `start..start+count-1`) en
/// una temporada, todos publicados con la misma fecha.
async fn seed_bulk(db: &Database, series_id: i64, season: i32, start: i32, count: i32) {
    for i in 0..count {
        let n = start + i;
        seed_episode(
            db,
            series_id,
            n,
            season,
            &format!("ep-{n:04}"),
            &format!("Episodio {n}"),
            "2026-06-01 10:00:00",
            "{}",
            None,
        )
        .await;
    }
}

// Meta completo (formato de producción: el import WXR y el admin escriben
// EpisodeMeta íntegro; JSON parcial no parsea — toc/custom son obligatorios
// para serde — y json_to_episode_meta caería a default descartando el audio).
const AUDIO_META: &str = r#"{"audio":{"url":"https://anchor.fm/s/5a5b39c/podcast/play/123/ep.mp3","duration":1425},"video":null,"software":null,"gist_id":null,"toc":[],"custom":{}}"#;

// ── Landing por temporada ───────────────────────────────────────────────────

#[tokio::test]
async fn landing_por_defecto_muestra_la_temporada_mas_reciente() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_bulk(&db, sid, 1, 1, 30).await; // T1: números 1..=30
    seed_bulk(&db, sid, 2, 31, 30).await; // T2: números 31..=60 (más reciente)

    let res = server.get("/podcast/").await;
    res.assert_status_ok();
    let body = norm(&res.text());

    // Solo la temporada más reciente (T2), en orden número DESC.
    assert!(
        body.contains("Episodio 60"),
        "falta el más reciente: {body}"
    );
    assert!(body.contains("Episodio 31"), "falta el menor de T2: {body}");
    assert!(
        !body.contains(">Episodio 30<"),
        "T1 no debe aparecer en el landing por defecto"
    );
    let pos_60 = body.find("Episodio 60").unwrap();
    let pos_31 = body.find("Episodio 31").unwrap();
    assert!(pos_60 < pos_31, "orden número DESC (60 antes que 31)");

    // Canonical fijo en la base.
    assert!(
        body.contains("rel=\"canonical\" href=\"https://skribo.example/podcast/\""),
        "canonical = base: {body}"
    );

    // Cabecera real: h1 «Podcasts» + intro con temporada.
    assert!(
        body.contains("<h1 class=\"page-title\">Podcasts</h1>"),
        "h1 real: {body}"
    );
    assert!(
        body.contains("El podcast de Linux y Open Source — Temporada 2"),
        "intro real con temporada: {body}"
    );

    // Grid real de tarjetas.
    assert!(
        body.contains("posts-grid posts-grid-podcast"),
        "wrapper de grid real: {body}"
    );
    assert!(body.contains("class=\"podcast-card"), "tarjetas article");

    // 30 episodios → una sola página: sin paginación plana.
    assert!(
        !body.contains("navigation pagination"),
        "30 episodios caben en una página (50/página)"
    );

    // Nav de temporadas: dropdown T2 (seleccionada) … T1, prev → ?season=1,
    // next deshabilitado (T2 es la más reciente) y recuento.
    assert!(
        body.contains("season-dropdown"),
        "dropdown de temporadas: {body}"
    );
    let sel = body
        .find("selected")
        .expect("hay opción seleccionada en el dropdown");
    assert!(
        body[sel.saturating_sub(120)..sel].contains("?season=2"),
        "la opción seleccionada es T2: {body}"
    );
    assert!(body.contains("?season=1"), "falta opción/enlace T1");
    assert!(
        body.contains("page-prev") && body.contains("?season=1"),
        "prev temporada → ?season=1: {body}"
    );
    assert!(
        body.contains("page-next") && body.contains("aria-disabled=\"true\""),
        "next temporada deshabilitado en la más reciente: {body}"
    );
    assert!(
        body.contains("30 episodios"),
        "recuento de la temporada: {body}"
    );
}

#[tokio::test]
async fn filtrar_por_temporada_con_query_season() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_bulk(&db, sid, 1, 1, 30).await;
    seed_bulk(&db, sid, 2, 31, 30).await;

    // ?season=1 filtra a T1; canonical sigue siendo la base.
    let body = norm(
        &server
            .get("/podcast/?season=1")
            .await
            .assert_status_ok()
            .text(),
    );
    assert!(body.contains("Episodio 30"), "T1 filtrada: {body}");
    assert!(body.contains("Episodio 1"), "T1 filtrada: {body}");
    assert!(
        !body.contains("Episodio 31"),
        "T2 fuera al filtrar T1: {body}"
    );
    assert!(
        body.contains("rel=\"canonical\" href=\"https://skribo.example/podcast/\""),
        "canonical = base con ?season: {body}"
    );
    assert!(body.contains("Temporada 1"), "intro/dropdown de T1: {body}");

    // Temporada inexistente o no numérica → comportamiento de la temporada
    // por defecto (sin 404 ni 400).
    for qs in ["?season=99", "?season=abc", "?season="] {
        let res = server.get(&format!("/podcast/{qs}")).await;
        res.assert_status_ok();
        let b = norm(&res.text());
        assert!(
            b.contains("Episodio 60"),
            "{qs} debe comportarse como la temporada por defecto (T2)"
        );
    }
}

// ── Paginación dentro de temporada ──────────────────────────────────────────

#[tokio::test]
async fn paginacion_dentro_de_temporada_grande() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_bulk(&db, sid, 1, 1, 120).await; // T1: 1..=120 → 3 páginas de 50

    // Página 2 (números DESC: posiciones 51-100 = números 70..=21).
    let res = server.get("/podcast/page/2/?season=1").await;
    res.assert_status_ok();
    let body = norm(&res.text());
    assert!(
        body.contains("Episodio 70"),
        "primero de la página 2: {body}"
    );
    assert!(
        body.contains("Episodio 21"),
        "último de la página 2: {body}"
    );
    assert!(
        !body.contains(">Episodio 71<"),
        "posición 50 (página 1) no debe salir: {body}"
    );
    assert!(
        !body.contains(">Episodio 20<"),
        "posición 101 (página 3) no debe salir: {body}"
    );

    // Canonical propio de la página (paridad real: /podcast/page/2/, sin season).
    assert!(
        body.contains("rel=\"canonical\" href=\"https://skribo.example/podcast/page/2/\""),
        "canonical propio de page/2: {body}"
    );
    // Título al estilo real: «… - Página 2».
    assert!(body.contains("Página 2"), "título de página 2: {body}");

    // Paginación plana real: página 1 → base con ?season; páginas 2+ → /page/N/?season.
    assert!(
        body.contains("href=\"/podcast/?season=1\""),
        "enlace a página 1 = base con ?season: {body}"
    );
    assert!(
        body.contains("href=\"/podcast/page/3/?season=1\""),
        "enlace a página 3: {body}"
    );
    assert!(
        body.contains("aria-current=\"page\"") && body.contains("page-numbers current"),
        "página actual marcada: {body}"
    );
    // 50 tarjetas en la página.
    assert_eq!(
        body.matches("class=\"podcast-card").count(),
        50,
        "50 por página"
    );

    // Página 1 por ruta /page/1/?season=1 → canonical = base.
    let body1 = norm(
        &server
            .get("/podcast/page/1/?season=1")
            .await
            .assert_status_ok()
            .text(),
    );
    assert!(
        body1.contains("rel=\"canonical\" href=\"https://skribo.example/podcast/\""),
        "page/1 canonical = base: {body1}"
    );
}

#[tokio::test]
async fn paginacion_muestra_puntos_entre_ventanas() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_bulk(&db, sid, 1, 1, 1000).await; // 20 páginas de 50

    // Página 5 de 20: ventana ±2 → [1] … [3..7] … [20] (2 grupos de puntos).
    // (El real nunca muestra puntos: sus temporadas suman ≤3 páginas; este
    // comportamiento es el ya establecido en skribo desde #143.)
    let body = norm(
        &server
            .get("/podcast/page/5/?season=1")
            .await
            .assert_status_ok()
            .text(),
    );
    assert_eq!(
        body.matches("page-numbers dots").count(),
        2,
        "puntos entre ventanas: {body}"
    );
    for n in [3, 4, 6, 7] {
        assert!(
            body.contains(&format!(">{n}</a>")),
            "falta el número de página {n} en la ventana"
        );
    }
    assert!(body.contains(">1</a>"), "falta la primera página");
    assert!(body.contains(">20</a>"), "falta la última página");
    assert!(body.contains("current\">5<"), "la actual es la 5");
}

// ── URLs legacy → 301 ───────────────────────────────────────────────────────

#[tokio::test]
async fn urls_legacy_de_paginacion_plana_redirigen_301() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_bulk(&db, sid, 1, 1, 60).await;
    seed_bulk(&db, sid, 2, 61, 30).await;

    // /page/2/ sin season → 301 a la base.
    let res = server.get("/podcast/page/2/").await;
    assert_eq!(res.status_code(), 301, "page/2 sin season → 301");
    assert!(
        res.headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|l| l.ends_with("/podcast/")),
        "Location = /podcast/"
    );

    // ?page=3 → 301 a la base.
    let res = server.get("/podcast/?page=3").await;
    assert_eq!(res.status_code(), 301);
    assert!(
        res.headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|l| l.ends_with("/podcast/")),
        "?page=3 → /podcast/"
    );

    // ?page=3&season=1 → 301 a /podcast/?season=1.
    let res = server.get("/podcast/?page=3&season=1").await;
    assert_eq!(res.status_code(), 301);
    assert!(
        res.headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|l| l.ends_with("/podcast/?season=1")),
        "?page+season → ?season"
    );

    // ?page=3&season=99 (inexistente) → 301 a la base.
    let res = server.get("/podcast/?page=3&season=99").await;
    assert_eq!(res.status_code(), 301);
    assert!(
        res.headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|l| l.ends_with("/podcast/")),
        "?page+season inválida → base"
    );
}

#[tokio::test]
async fn pagina_fuera_de_rango_redirige_301_a_la_temporada() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_bulk(&db, sid, 1, 1, 30).await;
    seed_bulk(&db, sid, 2, 31, 30).await; // T2: 30 episodios → 1 página

    // page/2/?season=2 (T2 tiene 1 página) → 301 a /podcast/?season=2.
    let res = server.get("/podcast/page/2/?season=2").await;
    assert_eq!(res.status_code(), 301, "fuera de rango → 301");
    assert!(
        res.headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|l| l.ends_with("/podcast/?season=2")),
        "Location conserva ?season"
    );

    // Temporada inexistente en la ruta page → 301 a la base.
    let res = server.get("/podcast/page/2/?season=99").await;
    assert_eq!(res.status_code(), 301);
    assert!(
        res.headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|l| l.ends_with("/podcast/")),
        "season inexistente → base"
    );
}

// ── Tarjetas reales ─────────────────────────────────────────────────────────

#[tokio::test]
async fn tarjeta_con_imagen_audio_overlay_y_player() {
    let (server, dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    // La variante -150x150 existe en disco (media_dir/_data/…).
    let thumb_dir = dir.path().join("media/_data/2026/12");
    std::fs::create_dir_all(&thumb_dir).unwrap();
    std::fs::write(thumb_dir.join("e854_sqr-150x150.jpg"), b"x").unwrap();

    seed_episode(
        &db,
        sid,
        861,
        9,
        "ep-861",
        "Ling-Harness contra OpenCode",
        "2026-12-28 10:00:00",
        AUDIO_META,
        Some("/wp-content/uploads/2026/12/e854_sqr-1200x1200.jpg"),
    )
    .await;

    let body = norm(&server.get("/podcast/").await.assert_status_ok().text());

    // Article real con data-url.
    assert!(
        body.contains("<article")
            && body.contains("class=\"podcast-card")
            && body.contains("data-url=\""),
        "article.podcast-card[data-url]: {body}"
    );
    // Layout + miniatura 150 (variante derivada, no la 1200).
    assert!(body.contains("podcast-archive-layout"), "layout real");
    assert!(
        body.contains("src=\"/wp-content/uploads/2026/12/e854_sqr-150x150.jpg\""),
        "thumb 150x150 derivada: {body}"
    );
    assert!(
        body.contains("width=\"150\"") && body.contains("height=\"150\""),
        "atributos 150x150: {body}"
    );
    // Overlay con el número de episodio.
    assert!(
        body.contains("episode-number episode-number-overlay\">861<"),
        "overlay nº: {body}"
    );
    // Título enlazado (h2) + fecha con día de semana + <time> machine-readable.
    assert!(
        body.contains("<h2 class=\"entry-title\"><a href=\"/podcast/ep-861/\""),
        "título h2 enlazado: {body}"
    );
    assert!(
        body.contains("lunes, 28 de diciembre de 2026"),
        "fecha con día de semana: {body}"
    );
    assert!(
        body.contains("<time datetime=\"2026-12-28"),
        "time machine-readable: {body}"
    );
    // Extracto.
    assert!(
        body.contains("podcast-description") && body.contains("Resumen de Ling-Harness"),
        "extracto: {body}"
    );
    // Toggle-player + contenedor con <audio>.
    assert!(
        body.contains("toggle-player-btn") && body.contains("aria-expanded=\"false\""),
        "toggle-player: {body}"
    );
    assert!(
        body.contains("podcast-player-container") && body.contains("style=\"display: none;\""),
        "contenedor player oculto: {body}"
    );
    assert!(
        body.contains("<audio") && body.contains("preload=\"metadata\""),
        "audio preload=metadata: {body}"
    );
    assert!(
        body.contains("src=\"https://anchor.fm/s/5a5b39c/podcast/play/123/ep.mp3\""),
        "audio con meta.audio.url: {body}"
    );
    // Controles del player (markup real; el JS llega en fase 3).
    assert!(
        body.contains("simple-podcast-controls") && body.contains("podcast-play-btn"),
        "controles del player: {body}"
    );
}

#[tokio::test]
async fn tarjeta_sin_imagen_es_solo_texto_sin_overlay() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        7,
        1,
        "ep-sin-img",
        "Episodio Sin Imagen",
        "2026-12-01 10:00:00",
        "{}",
        None,
    )
    .await;

    let body = norm(&server.get("/podcast/").await.assert_status_ok().text());
    assert!(!body.contains("podcast-thumbnail"), "sin thumbnail: {body}");
    assert!(
        !body.contains("episode-number-overlay"),
        "sin overlay de número: {body}"
    );
    // Scope al article: el header del sitio trae el logo <img>.
    let art_start = body.find("<article").expect("debe haber article");
    let art_end = art_start
        + body[art_start..]
            .find("</article>")
            .expect("cierra article");
    let card = &body[art_start..art_end];
    assert!(!card.contains("<img"), "sin img en la tarjeta: {body}");
    // Título, fecha y extracto sí.
    assert!(body.contains("Episodio Sin Imagen"));
    assert!(
        body.contains("martes, 1 de diciembre de 2026"),
        "fecha: {body}"
    );
    assert!(body.contains("Resumen de Episodio Sin Imagen"));
}

#[tokio::test]
async fn tarjeta_sin_audio_no_lleva_toggle_ni_player() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        3,
        1,
        "ep-sin-audio",
        "Episodio Sin Audio",
        "2026-12-01 10:00:00",
        "{}",
        None,
    )
    .await;

    let body = norm(&server.get("/podcast/").await.assert_status_ok().text());
    assert!(
        !body.contains("toggle-player-btn"),
        "sin toggle-player si no hay audio: {body}"
    );
    assert!(
        !body.contains("podcast-player-container"),
        "sin contenedor de player si no hay audio: {body}"
    );
    assert!(body.contains("Episodio Sin Audio"), "la tarjeta sigue ahí");
}

#[tokio::test]
async fn thumb_fallback_a_la_url_original_si_falta_la_variante_150() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    // featured_image_url sin variante -150x150 en disco → fallback 1200.
    seed_episode(
        &db,
        sid,
        5,
        1,
        "ep-fallback",
        "Episodio Fallback",
        "2026-12-01 10:00:00",
        "{}",
        Some("/wp-content/uploads/2026/12/e999_sqr-1200x1200.jpg"),
    )
    .await;

    let body = norm(&server.get("/podcast/").await.assert_status_ok().text());
    assert!(
        body.contains("src=\"/wp-content/uploads/2026/12/e999_sqr-1200x1200.jpg\""),
        "fallback a la URL original: {body}"
    );
    assert!(
        !body.contains("e999_sqr-150x150"),
        "no inventa la variante 150 si no existe: {body}"
    );
}

// ── Rutas /page/N/ y 404s (sobreviven al cambio) ────────────────────────────

#[tokio::test]
async fn page_ruta_serie_desconocida_o_numero_invalido_da_404() {
    let (server, _dir, db) = create_test_server().await;
    ensure_series(&db, "podcast", "podcast", "Podcast").await;
    let res_a = server.get("/sin-serie/page/2/").await;
    res_a.assert_status(axum::http::StatusCode::NOT_FOUND);
    let res_b = server.get("/podcast/page/abc/").await;
    res_b.assert_status(axum::http::StatusCode::NOT_FOUND);
}

// ── Las series no-podcast (show) también son card archive ──────────────────

#[tokio::test]
async fn series_show_renders_card_archive() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "programas", "show", "Programas").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "cap-uno",
        "Capítulo Uno",
        "2026-11-19 10:00:00",
        "{}",
        None,
    )
    .await;
    seed_episode(
        &db,
        sid,
        2,
        1,
        "cap-dos",
        "Capítulo Dos",
        "2026-11-20 10:00:00",
        "{}",
        None,
    )
    .await;

    let body = server.get("/programas/").await.assert_status_ok().text();
    assert!(
        body.contains("posts-grid-podcast"),
        "show series must render the card archive grid: {body}"
    );
    assert!(
        body.contains("podcast-archive-layout"),
        "show series cards must use podcast-archive-layout: {body}"
    );
    assert!(!body.contains("episode-list"));

    let det = server
        .get("/programas/cap-uno/")
        .await
        .assert_status_ok()
        .text();
    assert!(!det.contains("podcast-meta"));
    assert!(!det.contains("podcast-navigation"));
}
// ── Detalle de episodio (Fase 3: paridad atareao.es real) ──────────────────

/// Comentario sembrado directamente (el repo de comments no tiene seed de test).
async fn seed_comment(
    db: &Database,
    episode_id: i64,
    author: &str,
    status: &str,
    created_at: &str,
) {
    sqlx::query(
        "INSERT INTO comments (episode_id, author_name, content_md, content_html, status, created_at, updated_at) \
         VALUES (?, ?, 'hola', '<p>hola</p>', ?, ?, ?)",
    )
    .bind(episode_id)
    .bind(author)
    .bind(status)
    .bind(created_at)
    .bind(created_at)
    .execute(&db.write_pool)
    .await
    .unwrap();
}

async fn episode_id_by_slug(db: &Database, slug: &str) -> i64 {
    sqlx::query_scalar::<_, i64>("SELECT id FROM episodes WHERE slug = ?")
        .bind(slug)
        .fetch_one(&db.read_pool)
        .await
        .unwrap()
}

const META_1425: &str = r#"{"audio":{"url":"https://example.com/a.mp3","duration":1425},"video":null,"software":null,"gist_id":null,"toc":[],"custom":{}}"#;
const META_3725: &str = r#"{"audio":{"url":"https://example.com/b.mp3","duration":3725},"video":null,"software":null,"gist_id":null,"toc":[],"custom":{}}"#;

#[tokio::test]
async fn detalle_podcast_meta_real_fecha_autor_duracion_comentarios() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        836,
        1,
        "ep-meta",
        "Episodio Meta",
        "2026-10-01 10:00:00",
        META_1425,
        None,
    )
    .await;
    let ep_id = episode_id_by_slug(&db, "ep-meta").await;
    seed_comment(
        &db,
        ep_id,
        "Oscar Torrente Artero",
        "approved",
        "2026-10-03 12:46:56",
    )
    .await;
    seed_comment(&db, ep_id, "Ana", "approved", "2026-10-04 09:00:00").await;
    seed_comment(&db, ep_id, "Spam", "pending", "2026-10-04 10:00:00").await; // no cuenta

    let body = norm(
        &server
            .get("/podcast/ep-meta/")
            .await
            .assert_status_ok()
            .text(),
    );
    // Meta real (entry-meta): fecha día-de-semana con día con cero + autor
    // plano + duración HH:MM:SS + count de comentarios aprobados → #comments.
    assert!(body.contains("entry-meta"), "entry-meta real: {body}");
    assert!(body.contains("posted-on"), "posted-on: {body}");
    assert!(
        body.contains("datetime=\"2026-10-01"),
        "time machine-readable: {body}"
    );
    assert!(
        body.contains("jueves, 01 de octubre de 2026"),
        "fecha día semana con día con cero (paridad real): {body}"
    );
    assert!(
        body.contains("author vcard") && body.contains(">atareao<"),
        "autor «atareao» texto plano: {body}"
    );
    assert!(
        body.contains("<strong>Duración:</strong> 00:23:45"),
        "1425 s → 00:23:45 (HH:MM:SS con cero): {body}"
    );
    assert!(body.contains("entry-comments"), "entry-comments: {body}");
    assert!(
        body.contains("href=\"#comments\""),
        "enlace #comments: {body}"
    );
    assert!(
        body.contains("2 comentarios"),
        "sólo cuentan los aprobados (2, el pending no): {body}"
    );
    // El meta viejo «Temporada X · Episodio Y» desaparece (spec Fase 3).
    assert!(
        !body.contains("Temporada 1 · Episodio"),
        "meta viejo retirado: {body}"
    );
}

#[tokio::test]
async fn detalle_podcast_player_custom_con_audio() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-player",
        "Episodio Player",
        "2026-11-19 10:00:00",
        META_1425,
        None,
    )
    .await;

    let body = norm(
        &server
            .get("/podcast/ep-player/")
            .await
            .assert_status_ok()
            .text(),
    );
    // Player custom real: atareao-podcast-player + audio inline + controles.
    assert!(
        body.contains("atareao-podcast-player"),
        "player real: {body}"
    );
    assert!(
        body.contains("<audio") && body.contains("preload=\"metadata\""),
        "audio preload=metadata: {body}"
    );
    assert!(
        body.contains("src=\"https://example.com/a.mp3\""),
        "source con meta.audio.url: {body}"
    );
    assert!(body.contains("podcast-play-pause"), "play/pausa: {body}");
    assert!(
        body.contains("podcast-speed") && body.contains("1×"),
        "selector de velocidad: {body}"
    );
    assert!(
        body.contains("podcast-backward") && body.contains("podcast-forward"),
        "skip ±30 s: {body}"
    );
    assert!(
        body.contains("podcast-mute") && body.contains("podcast-volume"),
        "control de volumen: {body}"
    );
    assert!(
        body.contains("podcast-progress-bar") && body.contains("podcast-progress-filled"),
        "barra de progreso: {body}"
    );
    assert!(
        body.contains("podcast-current-time") && body.contains("podcast-duration"),
        "display de tiempo: {body}"
    );
}

#[tokio::test]
async fn detalle_podcast_sin_audio_no_lleva_player() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-sin-player",
        "Episodio Sin Player",
        "2026-11-19 10:00:00",
        "{}",
        None,
    )
    .await;

    let body = norm(
        &server
            .get("/podcast/ep-sin-player/")
            .await
            .assert_status_ok()
            .text(),
    );
    assert!(
        !body.contains("atareao-podcast-player"),
        "sin audio no hay player: {body}"
    );
    assert!(!body.contains("<audio"), "sin <audio>: {body}");
    // El resto del detalle sigue.
    assert!(body.contains("Episodio Sin Player"));
}

#[tokio::test]
async fn nav_vecinos_por_numero_aunque_cruce_fechas() {
    // Spec Fase 3: adyacencia por NÚMERO (season→number), no por fecha.
    // Cruce: ep-a nº1 publicado el 25, ep-b nº2 el 20, ep-c nº3 el 22.
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-a",
        "Episodio A",
        "2026-11-25 10:00:00",
        "{}",
        None,
    )
    .await;
    seed_episode(
        &db,
        sid,
        2,
        1,
        "ep-b",
        "Episodio B",
        "2026-11-20 10:00:00",
        "{}",
        None,
    )
    .await;
    seed_episode(
        &db,
        sid,
        3,
        1,
        "ep-c",
        "Episodio C",
        "2026-11-22 10:00:00",
        "{}",
        None,
    )
    .await;

    // ep-b (nº2): anterior = ep-a (nº1) aunque ep-b sea la más antigua por
    // fecha; siguiente = ep-c (nº3).
    let body = norm(&server.get("/podcast/ep-b/").await.assert_status_ok().text());
    assert!(
        body.contains("href=\"/podcast/ep-a/\" rel=\"prev\""),
        "prev por número pese al cruce de fechas: {body}"
    );
    assert!(
        body.contains("href=\"/podcast/ep-c/\" rel=\"next\""),
        "next por número: {body}"
    );

    // ep-a (nº1): extremo izquierdo → sin nav-previous.
    let a = norm(&server.get("/podcast/ep-a/").await.assert_status_ok().text());
    assert!(!a.contains("nav-previous"), "nº1 sin anterior: {a}");
    assert!(a.contains("href=\"/podcast/ep-b/\" rel=\"next\""));

    // ep-c (nº3): extremo derecho → sin nav-next.
    let c = norm(&server.get("/podcast/ep-c/").await.assert_status_ok().text());
    assert!(c.contains("href=\"/podcast/ep-b/\" rel=\"prev\""));
    assert!(!c.contains("nav-next"), "nº3 sin siguiente: {c}");
}

#[tokio::test]
async fn nav_vecinos_con_badge_extracto_y_subtitulos() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-nav-uno",
        "Episodio Uno",
        "2026-11-19 10:00:00",
        "{}",
        None,
    )
    .await;
    seed_episode(
        &db,
        sid,
        2,
        1,
        "ep-nav-dos",
        "Episodio Dos",
        "2026-11-20 10:00:00",
        "{}",
        None,
    )
    .await;

    let body = norm(
        &server
            .get("/podcast/ep-nav-uno/")
            .await
            .assert_status_ok()
            .text(),
    );
    // Nav rico real: post-navigation + subtítulos + badge nº + extracto.
    assert!(
        body.contains("post-navigation") && body.contains("Navegación entre episodios"),
        "nav real con aria-label: {body}"
    );
    assert!(
        body.contains("nav-subtitle") && body.contains("Siguiente"),
        "subtitle: {body}"
    );
    assert!(
        body.contains("chapter-number-badge\">2<"),
        "badge con el número del vecino: {body}"
    );
    assert!(
        body.contains("nav-desc") && body.contains("Resumen de Episodio Dos"),
        "extracto del vecino: {body}"
    );
}

#[tokio::test]
async fn detalle_podcast_duracion_hh_mm_ss_con_cero() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-d1425",
        "Ep A",
        "2026-11-19 10:00:00",
        META_1425,
        None,
    )
    .await;
    seed_episode(
        &db,
        sid,
        2,
        1,
        "ep-d3725",
        "Ep B",
        "2026-11-20 10:00:00",
        META_3725,
        None,
    )
    .await;
    seed_episode(
        &db,
        sid,
        3,
        1,
        "ep-dnone",
        "Ep C",
        "2026-11-21 10:00:00",
        "{}",
        None,
    )
    .await;

    let b1 = server
        .get("/podcast/ep-d1425/")
        .await
        .assert_status_ok()
        .text();
    assert!(
        b1.contains("<strong>Duración:</strong> 00:23:45"),
        "1425 s → 00:23:45: {b1}"
    );
    let b2 = server
        .get("/podcast/ep-d3725/")
        .await
        .assert_status_ok()
        .text();
    assert!(
        b2.contains("<strong>Duración:</strong> 01:02:05"),
        "3725 s → 01:02:05 (horas con cero): {b2}"
    );
    let b3 = server
        .get("/podcast/ep-dnone/")
        .await
        .assert_status_ok()
        .text();
    assert!(
        !b3.contains("Duración:"),
        "sin duración no se renderiza el span: {b3}"
    );
}

#[tokio::test]
async fn comentario_fecha_dia_semana_y_hora() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-com",
        "Episodio Com",
        "2026-10-01 10:00:00",
        "{}",
        None,
    )
    .await;
    let ep_id = episode_id_by_slug(&db, "ep-com").await;
    seed_comment(
        &db,
        ep_id,
        "Oscar Torrente Artero",
        "approved",
        "2026-10-03 12:46:56",
    )
    .await;

    let body = norm(
        &server
            .get("/podcast/ep-com/")
            .await
            .assert_status_ok()
            .text(),
    );
    assert!(
        body.contains("sábado, 03 de octubre de 2026 a las 12:46"),
        "fecha de comentario con día de semana y hora (paridad real): {body}"
    );
}

#[tokio::test]
async fn honeypot_comentario_se_rechaza_sin_persistir() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-hp",
        "Episodio HP",
        "2026-11-19 10:00:00",
        "{}",
        None,
    )
    .await;
    let ep_id = episode_id_by_slug(&db, "ep-hp").await;

    // POST con el honeypot (campo «website») relleno → mismo flujo de éxito
    // que un comentario válido (303 → #comments) pero NO persiste.
    let resp = server
        .post("/podcast/ep-hp/comments/")
        .form(&[
            ("author_name", "Bot"),
            ("content_md", "buy cheap stuff"),
            ("website", "http://spam.example"),
        ])
        .await;
    assert_eq!(resp.status_code().as_u16(), 303, "mismo flujo de éxito");
    assert!(
        resp.headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|l| l.ends_with("/podcast/ep-hp/#comments")),
        "redirect idéntico al de un comentario válido"
    );
    let n1: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM comments WHERE episode_id = ?")
        .bind(ep_id)
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(n1, 0, "honeypot relleno no persiste");

    // POST con honeypot vacío → persiste (303 también).
    let resp2 = server
        .post("/podcast/ep-hp/comments/")
        .form(&[
            ("author_name", "Ana"),
            ("content_md", "hola"),
            ("website", ""),
        ])
        .await;
    assert_eq!(resp2.status_code().as_u16(), 303);
    let n2: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM comments WHERE episode_id = ?")
        .bind(ep_id)
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(n2, 1, "comentario válido persiste");
}

#[tokio::test]
async fn imagen_destacada_en_detalle_con_og_image() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-uno",
        "Episodio Uno",
        "2026-12-07 10:00:00",
        "{}",
        Some("/wp-content/uploads/2026/12/e855_sqr-1200x1200.jpg"),
    )
    .await;

    let det = norm(&server.get("/podcast/ep-uno/").await.text());
    assert!(
        det.contains("post-thumbnail"),
        "figura post-thumbnail real: {det}"
    );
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

// ── Lote de pulido del detalle (post-fase 3) ──────────────────────────────
// Views con dedup IP/día, breadcrumb Podcast/Temporada, share (X/Mastodon/
// Telegram + nativo), article como card con nav/comentarios fuera (hermanas),
// comments-title con count e ir-arriba. Markup/CSS del theme real capturado
// en /tmp/real-detail-ia.html.

/// record_view deduplica por (episodio, ip, día): la misma IP el mismo día
/// cuenta una sola vez; otro día u otra IP sí suman.
#[tokio::test]
async fn views_record_dedup_por_ip_y_dia() {
    let (_server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-views",
        "Ep Views",
        "2026-12-01 10:00:00",
        "{}",
        None,
    )
    .await;
    let ep = episode_id_by_slug(&db, "ep-views").await;

    let v1 = skribo::content::episode_repo::record_view(&db.write_pool, ep, "hashA", "2026-12-01")
        .await
        .unwrap();
    let v2 = skribo::content::episode_repo::record_view(&db.write_pool, ep, "hashA", "2026-12-01")
        .await
        .unwrap();
    assert_eq!(v1, 1, "la primera view cuenta");
    assert_eq!(v2, 1, "misma IP/mismo día NO vuelve a contar (dedup)");

    let v3 = skribo::content::episode_repo::record_view(&db.write_pool, ep, "hashA", "2026-12-02")
        .await
        .unwrap();
    assert_eq!(v3, 2, "otro día sí cuenta");

    let v4 = skribo::content::episode_repo::record_view(&db.write_pool, ep, "hashB", "2026-12-02")
        .await
        .unwrap();
    assert_eq!(v4, 3, "otra IP el mismo día sí cuenta");
}

/// El header del detalle lleva views (contador), breadcrumb Podcast/Temporada
/// y los enlaces de compartir (X, Mastodon, Telegram) + botón nativo.
#[tokio::test]
async fn detalle_podcast_header_lleva_views_breadcrumb_y_share() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        9,
        9,
        "ep-hdr",
        "Ep Header",
        "2026-12-01 10:00:00",
        "{}",
        None,
    )
    .await;

    let body = norm(
        &server
            .get("/podcast/ep-hdr/")
            .await
            .assert_status_ok()
            .text(),
    );
    // Views: la GET actual cuenta 1 (dedup por IP/día en el test = 0.0.0.0).
    assert!(body.contains("atareao-views"), "atareao-views: {body}");
    assert!(body.contains("atareao-views-count"), "views count: {body}");
    assert!(body.contains("Vistas: 1"), "primera view = 1: {body}");
    // Views junto al contador de comentarios (indicación del usuario): el span
    // de views va detrás de entry-comments (dentro de entry-meta).
    let com_pos = body.find("entry-comments").expect("entry-comments");
    let views_pos = body.find("atareao-views").expect("atareao-views");
    assert!(
        com_pos < views_pos,
        "views detrás del contador de comentarios: {body}"
    );
    // Breadcrumb: Podcast → /podcast/ y Temporada 9 → ?season=9. Aserciones
    // específicas del breadcrumb: el nav de base.html también lleva un label
    // «Podcast», así que un `>Podcast<` suelto no prueba el breadcrumb.
    assert!(body.contains("entry-breadcrumb"), "breadcrumb: {body}");
    assert!(
        body.contains("breadcrumb-home\" href=\"/podcast/\">Podcast<"),
        "breadcrumb-home con href /podcast/ y texto: {body}"
    );
    assert!(
        body.contains("href=\"/podcast/?season=9\""),
        "breadcrumb Temporada 9 → /podcast/?season=9: {body}"
    );
    assert!(
        body.contains("Temporada 9"),
        "breadcrumb texto Temporada: {body}"
    );
    // Share: X + Mastodon + Telegram + nativo + label.
    assert!(body.contains("entry-share"), "entry-share: {body}");
    assert!(body.contains("Comparte en"), "share label: {body}");
    assert!(
        body.contains("twitter.com/intent/tweet"),
        "share X url: {body}"
    );
    assert!(body.contains("share-x"), "share X: {body}");
    assert!(
        body.contains("mastodon.social/share"),
        "share Mastodon url: {body}"
    );
    assert!(body.contains("share-mastodon"), "share Mastodon: {body}");
    assert!(
        body.contains("t.me/share/url"),
        "share Telegram url: {body}"
    );
    assert!(body.contains("share-telegram"), "share Telegram: {body}");
    assert!(body.contains("share-btn-native"), "share nativo: {body}");
}

/// El article es la card `.podcast-single` y el nav de vecinos + los
/// comentarios SON HERMANAS (van fuera del article, como el real).
#[tokio::test]
async fn detalle_podcast_article_card_nav_y_comentarios_fuera() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-card",
        "Ep Card",
        "2026-12-01 10:00:00",
        "<p>contenido</p>",
        None,
    )
    .await;
    // Vecino para que exista post-navigation.
    seed_episode(
        &db,
        sid,
        2,
        1,
        "ep-card2",
        "Ep Card 2",
        "2026-12-01 10:00:00",
        "<p>x</p>",
        None,
    )
    .await;

    let body = norm(
        &server
            .get("/podcast/ep-card/")
            .await
            .assert_status_ok()
            .text(),
    );
    assert!(
        body.contains("episode-detail podcast-single"),
        "article es la card: {body}"
    );
    let art_end = body.find("</article>").expect("cierra el article");
    let nav_pos = body.find("post-navigation").expect("post-navigation");
    let com_pos = body.find("comments-area").expect("comments-area");
    assert!(art_end < nav_pos, "nav fuera del article: {body}");
    assert!(art_end < com_pos, "comentarios fuera del article: {body}");
}

/// La zona de comentarios es una card `.comments-area` con un
/// `.comments-title` real («N comentario(s) en "título"»).
#[tokio::test]
async fn comments_area_titulo_real_con_count() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-com",
        "Ep Com",
        "2026-12-01 10:00:00",
        "<p>x</p>",
        None,
    )
    .await;
    let ep = episode_id_by_slug(&db, "ep-com").await;
    seed_comment(&db, ep, "Ana", "approved", "2026-12-02 10:00:00").await;

    let body = norm(
        &server
            .get("/podcast/ep-com/")
            .await
            .assert_status_ok()
            .text(),
    );
    assert!(body.contains("comments-area"), "comments-area card: {body}");
    assert!(body.contains("comments-title"), "comments-title: {body}");
    assert!(body.contains("comments-count"), "comments-count: {body}");
    assert!(
        body.contains(">1</span> comentario en"),
        "count singular: {body}"
    );
    assert!(body.contains("Ep Com"), "título en comments-title: {body}");
}

/// El botón ir-arriba (#back-to-top) vive en base.html → presente en todo
/// página, incluido el detalle.
#[tokio::test]
async fn back_to_top_button_en_el_detalle() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-btt",
        "Ep Btt",
        "2026-12-01 10:00:00",
        "<p>x</p>",
        None,
    )
    .await;

    let body = norm(
        &server
            .get("/podcast/ep-btt/")
            .await
            .assert_status_ok()
            .text(),
    );
    assert!(
        body.contains("id=\"back-to-top\""),
        "botón back-to-top: {body}"
    );
    assert!(
        body.contains("Volver arriba"),
        "aria-label back-to-top: {body}"
    );
}
