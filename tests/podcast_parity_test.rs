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

// ── El resto de series no cambia ────────────────────────────────────────────

#[tokio::test]
async fn series_show_conserva_su_marcaje_actual() {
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
        body.contains("episode-list"),
        "las series show siguen con la lista por temporadas"
    );
    assert!(!body.contains("posts-grid-podcast"));

    let det = server
        .get("/programas/cap-uno/")
        .await
        .assert_status_ok()
        .text();
    assert!(!det.contains("podcast-meta"));
    assert!(!det.contains("podcast-navigation"));
}

// ── Detalle de episodio (fase 3 lo rediseñará; regresión por ahora) ─────────

#[tokio::test]
async fn detalle_podcast_muestra_meta_y_nav_anterior_siguiente() {
    let (server, _dir, db) = create_test_server().await;
    let sid = ensure_series(&db, "podcast", "podcast", "Podcast").await;
    seed_episode(
        &db,
        sid,
        1,
        1,
        "ep-uno",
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
        "ep-dos",
        "Episodio Dos",
        "2026-11-23 10:00:00",
        "{}",
        None,
    )
    .await;
    seed_episode(
        &db,
        sid,
        3,
        1,
        "ep-tres",
        "Episodio Tres",
        "2026-11-26 10:00:00",
        "{}",
        None,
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
    // FASE 3: el detalle pasa a adyacencia por número; este test se actualizará
    // entonces (spec: «Prev/next por número pese al cruce de fechas»).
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
        1,
        "ep-con-audio",
        "Episodio Con Audio",
        "2026-11-19 10:00:00",
        r#"{"audio":{"url":"https://example.com/a.mp3","duration":3725},"video":null,"software":null,"gist_id":null,"toc":[],"custom":{}}"#,
        None,
    )
    .await;
    seed_episode(
        &db,
        sid,
        2,
        1,
        "ep-sin-audio",
        "Episodio Sin Audio",
        "2026-11-20 10:00:00",
        "{}",
        None,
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
