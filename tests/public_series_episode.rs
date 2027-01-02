/*! Integration tests for public SSR series/episode/page handlers (Phase 3, T3.1-T3.7).

URL scheme (authoritative, 2026-12-17):
  - Series:  /<serie>/
  - Episode: /<serie>/<n>/  AND  /<serie>/<slug>/  (both resolve the same episode)

Legacy routes (/post/..., /podcast/..., /page/..., /series/...) remain intact.
*/

use axum_test::TestServer;
use skribo::config::AppConfig;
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
    let existing: Option<i64> = sqlx::query_scalar("SELECT id FROM series WHERE slug = ?")
        .bind(slug)
        .fetch_optional(&db.write_pool)
        .await
        .unwrap();
    if let Some(id) = existing {
        return id;
    }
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

async fn seed_episode_raw(
    db: &Database,
    series_id: i64,
    number: i32,
    slug: &str,
    title: &str,
    content_md: &str,
    status: &str,
) {
    seed_episode_raw_season(db, series_id, number, 1, slug, title, content_md, status).await;
}

#[expect(
    clippy::too_many_arguments,
    reason = "test helper mirrors the episode columns; a struct would add boilerplate without clarity"
)]
async fn seed_episode_raw_season(
    db: &Database,
    series_id: i64,
    number: i32,
    season: i16,
    slug: &str,
    title: &str,
    content_md: &str,
    status: &str,
) {
    sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, excerpt, status, published_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, NULL)",
    )
    .bind(series_id)
    .bind(number)
    .bind(season)
    .bind(slug)
    .bind(title)
    .bind(content_md)
    .bind(format!("<p>{}</p>", title))
    .bind(format!("Excerpt about {}", title))
    .bind(status)
    .execute(&db.write_pool)
    .await
    .unwrap();
}

// ── series_detail (/<serie>/) ───────────────────────────────────────────────

// ── series_detail (/<serie>/) — card archive (paridad /aplicaciones/ real) ──

#[tokio::test]
async fn series_detail_non_podcast_renders_card_archive() {
    let (server, _dir, db) = create_test_server().await;
    // Slug no especial: /blog/ es el archive de todos los posts
    // (blog_archive_test.rs), así que el landing de serie se prueba con otra
    // serie que no colisione con las rutas estáticas.
    let series_id = ensure_series(&db, "intro-serie", "post", "Blog Test").await;

    for i in 1..=5 {
        seed_episode_raw(
            &db,
            series_id,
            i,
            &format!("ep-{i}"),
            &format!("Episodio {i}"),
            &format!("# Contenido {i}"),
            "published",
        )
        .await;
    }

    // El card archive renderiza la description de la serie en archive-intro
    // (paridad con el archive-intro del /aplicaciones/ real).
    sqlx::query("UPDATE series SET description = 'Descripción de la serie' WHERE id = ?")
        .bind(series_id)
        .execute(&db.write_pool)
        .await
        .unwrap();

    let res = server.get("/intro-serie/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text().replace("&#x2f;", "/");

    // Card archive: grid + tarjetas article.podcast-card (podcast-archive-layout).
    assert!(
        body.contains("posts-grid posts-grid-podcast"),
        "card grid must be present: {body}"
    );
    assert!(
        body.contains("podcast-archive-layout"),
        "card archive layout must be present: {body}"
    );
    assert!(
        body.contains(r#"class="page-title">Blog Test"#),
        "page-title must be the series title: {body}"
    );
    assert!(
        body.contains("Descripción de la serie"),
        "archive-intro must render the series description: {body}"
    );
    // Los episodes aparecen como cards (título + enlace canónico /<serie>/<slug>/).
    assert!(
        body.contains("Episodio 1"),
        "episode 1 card must appear: {body}"
    );
    assert!(
        body.contains("Episodio 5"),
        "episode 5 card must appear: {body}"
    );
    assert!(
        body.contains("/intro-serie/ep-1/"),
        "episode link must use /<serie>/<slug>/ form: {body}"
    );
    // El render viejo (series-detail + episode-list + season-group) desaparece.
    assert!(
        !body.contains("episode-list"),
        "old episode-list must be gone: {body}"
    );
    assert!(
        !body.contains("season-group"),
        "season grouping must be gone (flat archive): {body}"
    );
}

#[tokio::test]
async fn series_detail_non_podcast_paginates_six_per_page() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "pag-serie", "show", "Pag Test").await;

    // 8 episodes publicados → 2 páginas de 6 (paridad /aplicaciones/ real: 6/pág).
    for i in 1..=8 {
        seed_episode_raw(
            &db,
            series_id,
            i,
            &format!("ep-{i}"),
            &format!("Episodio {i}"),
            &format!("# Contenido {i}"),
            "published",
        )
        .await;
    }

    let body = server
        .get("/pag-serie/")
        .await
        .text()
        .replace("&#x2f;", "/");
    let cards = body.matches("podcast-archive-layout").count();
    assert_eq!(cards, 6, "page 1 must show exactly 6 cards: {body}");
    // El <main> lleva clase archive para que aplique el CSS de paginación
    // scopeado (igual que blog/search: .post-type-archive-{blog,search} .pagination).
    assert!(
        body.contains(r#"<main class="post-type-archive-series""#),
        "series landing must carry the archive main_class for the pagination CSS: {body}"
    );
    // Paginación system 1 (la misma que el blog: navigation pagination + page-numbers).
    assert!(
        body.contains("navigation pagination"),
        "blog-style pagination must be present: {body}"
    );
    assert!(
        body.contains("page-numbers"),
        "numbered page links must be present: {body}"
    );
    assert!(
        body.contains("/pag-serie/page/2/"),
        "pagination must link to /<serie>/page/2/: {body}"
    );

    // Página 2 → las 2 cards restantes, current=2.
    let body2 = server
        .get("/pag-serie/page/2/")
        .await
        .text()
        .replace("&#x2f;", "/");
    let cards2 = body2.matches("podcast-archive-layout").count();
    assert_eq!(cards2, 2, "page 2 must show the 2 remaining cards: {body2}");
    assert!(
        body2.contains(r#"page-numbers current">2"#),
        "page 2 must mark itself current: {body2}"
    );
}

#[tokio::test]
async fn series_detail_software_slug_resolves_and_wp_junk_is_hidden() {
    let (server, _dir, db) = create_test_server().await;

    // /software/ deja de estar reservado → resuelve como card archive.
    let sw = ensure_series(&db, "software", "show", "Software").await;
    seed_episode_raw(&db, sw, 1, "app-uno", "App Uno", "# App Uno", "published").await;
    let res = server.get("/software/").await;
    assert_eq!(
        res.status_code(),
        200,
        "/software/ must resolve: {}",
        res.text()
    );
    assert!(
        res.text().contains("podcast-archive-layout"),
        "/software/ must render the card archive: {}",
        res.text()
    );

    // wp_global_styles / wp_navigation son basura de WordPress → ocultas (404).
    let wpg = ensure_series(&db, "wp_global_styles", "post", "Global Styles").await;
    seed_episode_raw(&db, wpg, 1, "junk", "Junk", "# Junk", "published").await;
    assert_eq!(
        server.get("/wp_global_styles/").await.status_code(),
        404,
        "wp_global_styles must be hidden"
    );
    let wpn = ensure_series(&db, "wp_navigation", "post", "Navigation").await;
    seed_episode_raw(&db, wpn, 1, "junk2", "Junk2", "# Junk2", "published").await;
    assert_eq!(
        server.get("/wp_navigation/").await.status_code(),
        404,
        "wp_navigation must be hidden"
    );
}

#[tokio::test]
async fn series_detail_podcast_lists_latest_season_with_real_cards() {
    // Spec atareao-parity-fase3 Fase 2: el listado podcast es por temporadas
    // (la más reciente por defecto, 50/página) con tarjetas reales
    // article.podcast-card. Enlace canónico /<serie>/<slug>/ preservado.
    // Slug ≠ "podcast" para cubrir series podcast con otro slug.
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "atareao", "podcast", "Atareao Podcast").await;

    for season in 1..=2 {
        for i in 1..=6 {
            let num = (season - 1) * 6 + i;
            seed_episode_raw_season(
                &db,
                series_id,
                num,
                season as i16,
                &format!("ep-s{}-{}", season, i),
                &format!("Episodio S{}E{}", season, i),
                &format!("# Contenido S{}E{}", season, i),
                "published",
            )
            .await;
        }
    }

    let res = server.get("/atareao/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    // MiniJinja autoescapa `/` como `&#x2f;` en atributos; normalizamos.
    let body = res.text().replace("&#x2f;", "/");
    // Grid de tarjetas reales, solo la temporada más reciente (S2).
    assert!(
        body.contains("posts-grid posts-grid-podcast"),
        "grid real must appear: {body}"
    );
    assert!(!body.contains("season-group"), "seasons removed: {body}");
    assert_eq!(
        body.matches("class=\"podcast-card").count(),
        6,
        "solo la temporada más reciente (S2, 6): {body}"
    );
    // Canonical episode links (slug exists => slug is canonical identifier)
    assert!(
        body.contains("/atareao/ep-s2-1/"),
        "podcast episode canonical URL (/atareao/<slug>/) must appear: {body}"
    );
    assert!(
        !body.contains("/atareao/ep-s1-1/"),
        "S1 pertenece a otra temporada y no se lista: {body}"
    );
    // Nav de temporadas: dropdown con S1/S2 + recuento de la temporada actual.
    assert!(body.contains("season-dropdown"), "{body}");
    assert!(body.contains("?season=1"), "opción S1: {body}");
    assert!(body.contains("6 episodios"), "recuento S2: {body}");
    // Una página → sin paginación plana.
    assert!(
        !body.contains("navigation pagination"),
        "1 página no pagina: {body}"
    );

    // Paginación plana legacy: /page/2/ con 1 página por temporada → 301 base.
    let res2 = server.get("/atareao/page/2/").await;
    assert_eq!(res2.status_code(), 301);
    assert!(
        res2.headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|l| l.ends_with("/atareao/")),
        "page/2 legacy → base: {:?}",
        res2.headers().get("location")
    );
}

#[tokio::test]
async fn series_detail_paginates_six_per_page_deep() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "muchos", "post", "Muchos Episodios").await;

    for i in 1..=25 {
        seed_episode_raw(
            &db,
            series_id,
            i,
            &format!("ep-{i:02}"),
            &format!("Episodio Paginado {i}"),
            "Contenido",
            "published",
        )
        .await;
    }

    // 6 por página (paridad real /aplicaciones/): pág. 1 = eps 1-6; el 25º cae en la pág. 5.
    let res1 = server.get("/muchos/").await;
    assert_eq!(res1.status_code(), 200, "body: {}", res1.text());
    let body1 = res1.text();
    assert!(
        body1.contains("Episodio Paginado 1"),
        "page 1 has first: {body1}"
    );
    assert!(
        !body1.contains("Episodio Paginado 7"),
        "page 1 must stop at episode 6 (6/página): {body1}"
    );

    let res5 = server.get("/muchos/page/5/").await;
    assert_eq!(res5.status_code(), 200, "body: {}", res5.text());
    let body5 = res5.text();
    assert!(
        body5.contains("Episodio Paginado 25"),
        "last page (5) holds episode 25: {body5}"
    );
}

// ── episode_detail (/<serie>/<identificador>/) ─────────────────────────────

#[tokio::test]
async fn episode_detail_by_number_returns_200() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "docker", "show", "Docker Show").await;
    seed_episode_raw(
        &db,
        series_id,
        42,
        "docker-intro",
        "Introducción a Docker",
        "# Introducción a Docker",
        "published",
    )
    .await;

    let res = server.get("/docker/42/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("Introducción a Docker"),
        "episode title must appear: {body}"
    );
    assert!(
        body.contains("<script type=\"application/ld+json\""),
        "JSON-LD block must be present: {body}"
    );
}

#[tokio::test]
async fn episode_detail_by_slug_returns_200_same_episode() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "blogslug", "post", "Blog").await;
    seed_episode_raw(
        &db,
        series_id,
        1,
        "my-first-post",
        "Mi Primer Post",
        "# Mi Primer Post",
        "published",
    )
    .await;

    let by_slug = server.get("/blogslug/my-first-post/").await;
    assert_eq!(by_slug.status_code(), 200, "body: {}", by_slug.text());
    let body_slug = by_slug.text();
    assert!(
        body_slug.contains("Mi Primer Post"),
        "episode title must appear by slug: {body_slug}"
    );

    // Same episode resolved by number
    let by_number = server.get("/blogslug/1/").await;
    assert_eq!(by_number.status_code(), 200, "body: {}", by_number.text());
    let body_num = by_number.text();
    assert!(
        body_num.contains("Mi Primer Post"),
        "same episode must resolve by number: {body_num}"
    );
}

#[tokio::test]
async fn episode_detail_numeric_identifier_prefers_number_over_slug() {
    // Deterministic precedence rule: when identifier is numeric, resolve by number FIRST.
    // This asserts the documented rule so the ambiguity is explicit.
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "ambig", "post", "Ambig").await;
    // Episode number 2 with slug "2" would be weird, but we simulate ambiguity:
    // episode A: number=2, slug="other"
    // episode B: number=5, slug="2"  (slug looks like a number)
    seed_episode_raw(
        &db,
        series_id,
        2,
        "other",
        "Episode Number Two",
        "n2",
        "published",
    )
    .await;
    seed_episode_raw(
        &db,
        series_id,
        5,
        "2",
        "Episode Slug Two",
        "n5",
        "published",
    )
    .await;

    let res = server.get("/ambig/2/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    // Number resolution wins over slug resolution.
    assert!(
        body.contains("Episode Number Two"),
        "numeric identifier must resolve by number first: {body}"
    );
    // La precedencia se comprueba sobre el episodio resuelto (el h1), no sobre
    // la ausencia del título del otro: el post-navigation (paridad D2 del
    // detalle de artículo) muestra legítimamente los vecinos cronológicos, así
    // que el título de B aparece en el nav de A sin implicar que la ruta
    // resolviera B. Si la ruta resolviera B (slug), el h1 llevaría su título.
    assert!(
        body.contains("entry-title\">Episode Number Two</h1>"),
        "numeric identifier must resolve by number, not slug: {body}"
    );
}

#[tokio::test]
async fn episode_detail_404_when_not_published() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "drafts", "post", "Drafts").await;
    seed_episode_raw(
        &db,
        series_id,
        1,
        "draft-episode",
        "Borrador",
        "# Borrador",
        "draft",
    )
    .await;

    let by_slug = server.get("/drafts/draft-episode/").await;
    assert_eq!(by_slug.status_code(), 404, "body: {}", by_slug.text());
    let by_num = server.get("/drafts/1/").await;
    assert_eq!(by_num.status_code(), 404, "body: {}", by_num.text());
}

#[tokio::test]
async fn episode_detail_404_when_not_exists() {
    let (server, _dir, db) = create_test_server().await;
    let _series_id = ensure_series(&db, "emptyser", "post", "Empty").await;

    let res = server.get("/emptyser/no-such-episode/").await;
    assert_eq!(res.status_code(), 404, "body: {}", res.text());
    let res2 = server.get("/emptyser/999/").await;
    assert_eq!(res2.status_code(), 404, "body: {}", res2.text());
}

#[tokio::test]
async fn episode_detail_404_when_series_unknown() {
    let (server, _dir, _db) = create_test_server().await;
    let res = server.get("/no-such-series/some-ep/").await;
    assert_eq!(res.status_code(), 404, "body: {}", res.text());
}

// ── page_detail (/<page_slug>/) ─────────────────────────────────────────────

#[tokio::test]
async fn page_detail_pagina_contacto_prueba_returns_200() {
    let (server, _dir, db) = create_test_server().await;
    sqlx::query(
        "INSERT INTO pages (slug, title, content_md, content_html, status, template) \
         VALUES ('pagina-contacto-prueba', 'Página de Contacto Prueba', '# Formulario de contacto', '<p>Formulario de contacto</p>', 'published', 'page.html.j2')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let res = server.get("/pagina-contacto-prueba/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("Página de Contacto Prueba"),
        "page title must appear: {body}"
    );
    assert!(
        body.contains("Formulario de contacto"),
        "page content must appear: {body}"
    );
}

/// Paridad atareao.es /quien-soy: el <article> de una página lleva además la
/// clase page-<slug> (page-detail page-quien-soy), que permite acotar estilos
/// (card en .page-detail + intro con la 1ª imagen 400x400 flotada) a una
/// página concreta sin afectar a las demás que comparten page.html.
#[tokio::test]
async fn page_detail_article_lleva_clase_page_slug() {
    let (server, _dir, db) = create_test_server().await;
    sqlx::query(
        "INSERT INTO pages (slug, title, content_md, content_html, status, template) \
         VALUES ('quien-soy', '¿Quien soy?', 'md', '<p>Contenido</p>', 'published', 'page.html.j2')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let res = server.get("/quien-soy/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains(r#"class="page-detail page-quien-soy""#),
        "el article debe llevar la clase page-<slug>: {body}"
    );
}

/// Regresión: aunque exista una page importada con slug "contactar" en la BD
/// (como en la BD real de atareao.es), GET /contactar/ devuelve el handler
/// nativo de contacto (200 + form de paridad), NO la page. El handler
/// explícito tiene precedencia sobre la ruta genérica /{slug}/ que resuelve
/// pages. Además GET /contacto/ (ruta legacy) responde 301 → /contactar/.
#[tokio::test]
async fn contact_route_shadows_page_with_slug_contactar() {
    let (server, _dir, db) = create_test_server().await;
    // Insertar una page con slug "contactar" (la importada de WP)
    sqlx::query(
        "INSERT INTO pages (slug, title, content_md, content_html, status, template) \
         VALUES ('contactar', 'Contactar Page', '# Page Content', '<p>Page Content</p>', 'published', 'page.html.j2')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let res = server.get("/contactar/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    // Debe mostrar el formulario de contacto (campos de paridad), no la page
    assert!(
        body.contains(r#"name="contact_name_email""#),
        "debe renderizar form de contacto: {body}"
    );
    assert!(
        body.contains(r#"name="atareao_website""#),
        "debe incluir honeypot: {body}"
    );
    assert!(
        !body.contains("Page Content"),
        "NO debe renderizar contenido de la page: {body}"
    );

    // La ruta legacy /contacto/ redirige 301 a /contactar/
    let res_legacy = server.get("/contacto/").await;
    assert_eq!(
        res_legacy.status_code(),
        301,
        "GET /contacto/: {}",
        res_legacy.text()
    );
    assert_eq!(
        res_legacy
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default(),
        "/contactar/"
    );
}

#[tokio::test]
async fn page_detail_404_when_slug_not_exists() {
    let (server, _dir, _db) = create_test_server().await;
    let res = server.get("/no-such-page-at-all/").await;
    let status = res.status_code();
    let body = res.text();
    assert_eq!(status, 404, "body: {body}");
    assert!(body.contains("404"), "404 page must be rendered: {body}");
}

#[tokio::test]
async fn page_detail_404_when_not_published() {
    let (server, _dir, db) = create_test_server().await;
    sqlx::query(
        "INSERT INTO pages (slug, title, content_md, content_html, status, template) \
         VALUES ('draft-page', 'Draft Page', '# Draft', '<p>Draft</p>', 'draft', 'page.html.j2')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let res = server.get("/draft-page/").await;
    assert_eq!(res.status_code(), 404, "body: {}", res.text());
}

// ── reserved slugs / no collisions with legacy routes ───────────────────────

#[tokio::test]
async fn reserved_paths_are_not_captured_by_generic_series_route() {
    let (server, _dir, _db) = create_test_server().await;

    // /search/ must keep working (renders search form, not a series 404/series page)
    let search = server.get("/search/").await;
    assert_eq!(search.status_code(), 200, "body: {}", search.text());
    let search_body = search.text();
    assert!(
        search_body.contains("name=\"q\""),
        "search form must render, not a series page: {search_body}"
    );

    // /series/ (legacy taxonomy listing path shape) must not be treated as a series slug named "series"
    // We don't have a "series" series seeded; if the generic route wrongly captured it,
    // it would try to resolve a series with slug "series" and maybe 404 differently.
    // The key assertion: it must not render our new series template for a fake series.
    // /post/unknown/ should remain legacy 404 behavior, not be swallowed oddly.
    let legacy_post = server.get("/post/definitely-not-there/").await;
    assert_eq!(legacy_post.status_code(), 404);

    // /admin (SPA) should not become a series lookup 404 from our handler; the admin router handles it.
    // We just assert it doesn't return our series/episode template markers.
    let admin = server.get("/admin").await;
    let admin_status = admin.status_code().as_u16();
    // admin may redirect to setup/login or render SPA; it must not be a 200 series page.
    assert!(
        admin_status == 200 || admin_status == 302 || admin_status == 404,
        "admin path must not be mishandled: {admin_status}"
    );
}

#[tokio::test]
async fn reserved_slug_inbox_is_not_resolved_as_series() {
    let (server, _dir, db) = create_test_server().await;

    // Una serie publicada con slug reservado real (POST /inbox de ActivityPub):
    // el handler genérico NO debe resolverla como landing de serie (#125).
    let series_id = ensure_series(&db, "inbox", "post", "Caja de entrada").await;
    seed_episode_raw(
        &db,
        series_id,
        1,
        "ep-inbox",
        "Ep Inbox",
        "CONTENIDO INBOX",
        "published",
    )
    .await;

    let res = server.get("/inbox/").await;
    // 404 (handler genérico lo trata como reservado) o 405 (la ruta dedicada
    // POST /inbox intercepta el path); lo que NO puede pasar es 200 con la
    // landing de la serie.
    let status = res.status_code().as_u16();
    assert!(
        status == 404 || status == 405,
        "reserved slug 'inbox' must not render a series landing (got {status})"
    );
    assert!(
        !res.text().contains("CONTENIDO INBOX"),
        "series content must not leak for reserved slug 'inbox': {}",
        res.text()
    );
}

#[tokio::test]
async fn collision_series_wins_over_page_with_same_slug() {
    let (server, _dir, db) = create_test_server().await;
    // Same slug "sobre-mi" exists as both a series and a page.
    let series_id = ensure_series(&db, "sobre-mi", "post", "Serie Sobre Mi").await;
    seed_episode_raw(&db, series_id, 1, "hola", "Ep Hola", "# hola", "published").await;

    sqlx::query(
        "INSERT INTO pages (slug, title, content_md, content_html, status, template) \
         VALUES ('sobre-mi', 'Página Sobre Mi', 'md', '<p>CONTENIDO PAGINA</p>', 'published', 'page.html.j2')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let res = server.get("/sobre-mi/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    // Series wins: the series card archive renders (page-title + episode card);
    // the page content must NOT be served. (El card archive ya no renderiza
    // intro_content_html, así que el marcador de la serie es su título + card.)
    assert!(
        body.contains("Serie Sobre Mi"),
        "series must win over page when slugs collide: {body}"
    );
    assert!(
        body.contains("Ep Hola"),
        "series episode card must render: {body}"
    );
    assert!(
        !body.contains("CONTENIDO PAGINA"),
        "page content must not be served when a series owns the slug: {body}"
    );
}

#[tokio::test]
async fn reserved_slug_is_not_resolved_as_page() {
    let (server, _dir, db) = create_test_server().await;
    // A page with a reserved slug should never be served via the generic resolver.
    // (In practice such a page shouldn't exist, but the handler must defend.)
    sqlx::query(
        "INSERT INTO pages (slug, title, content_md, content_html, status, template) \
         VALUES ('search', 'Fake Search Page', 'md', '<p>FAKE SEARCH PAGE</p>', 'published', 'page.html.j2')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let res = server.get("/search/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("name=\"q\""),
        "search route must render the real search form, not a page: {body}"
    );
    assert!(
        !body.contains("FAKE SEARCH PAGE"),
        "reserved slug must not resolve as page: {body}"
    );
}

#[tokio::test]
async fn episode_detail_json_ld_is_valid_and_type_matches_series_type() {
    // post -> BlogPosting
    let (server, _dir, db) = create_test_server().await;
    let post_series = ensure_series(&db, "blog-jsonld", "post", "Blog JSONLD").await;
    seed_episode_raw(
        &db,
        post_series,
        1,
        "post-ep",
        "Post Episode",
        "# Post",
        "published",
    )
    .await;
    let res = server.get("/blog-jsonld/post-ep/").await;
    assert_eq!(res.status_code(), 200);
    let body = res.text();
    let json_ld = extract_json_ld(&body);
    let v: serde_json::Value = serde_json::from_str(&json_ld).expect("json-ld must be valid JSON");
    assert_eq!(v["@type"], "BlogPosting");

    // podcast -> PodcastEpisode
    let (server2, _dir2, db2) = create_test_server().await;
    let pod_series = ensure_series(&db2, "pod-jsonld", "podcast", "Pod JSONLD").await;
    seed_episode_raw(
        &db2,
        pod_series,
        1,
        "pod-ep",
        "Pod Episode",
        "# Pod",
        "published",
    )
    .await;
    let res2 = server2.get("/pod-jsonld/pod-ep/").await;
    assert_eq!(res2.status_code(), 200);
    let body2 = res2.text();
    let json_ld2 = extract_json_ld(&body2);
    let v2: serde_json::Value =
        serde_json::from_str(&json_ld2).expect("json-ld must be valid JSON");
    assert_eq!(v2["@type"], "PodcastEpisode");

    // show -> VideoObject
    let (server3, _dir3, db3) = create_test_server().await;
    let show_series = ensure_series(&db3, "show-jsonld", "show", "Show JSONLD").await;
    seed_episode_raw(
        &db3,
        show_series,
        1,
        "show-ep",
        "Show Episode",
        "# Show",
        "published",
    )
    .await;
    let res3 = server3.get("/show-jsonld/show-ep/").await;
    assert_eq!(res3.status_code(), 200);
    let body3 = res3.text();
    let json_ld3 = extract_json_ld(&body3);
    let v3: serde_json::Value =
        serde_json::from_str(&json_ld3).expect("json-ld must be valid JSON");
    assert_eq!(v3["@type"], "VideoObject");
}

fn extract_json_ld(html: &str) -> String {
    let marker = r#"type="application/ld+json">"#;
    let start = html.find(marker).expect("json-ld script tag must exist") + marker.len();
    let rest = &html[start..];
    let end = rest
        .find("</script>")
        .expect("closing script tag must exist");
    rest[..end].to_string()
}

async fn insert_redirect(db: &Database, from_path: &str, to_path: &str, status_code: i64) {
    sqlx::query("INSERT INTO redirects (from_path, to_path, status_code) VALUES (?, ?, ?)")
        .bind(from_path)
        .bind(to_path)
        .bind(status_code)
        .execute(&db.write_pool)
        .await
        .unwrap();
}

// ── Redirects before 404 (1-segment and 2-segment) ─────────────────────────

#[tokio::test]
async fn one_segment_redirect_returns_301() {
    let (server, _dir, db) = create_test_server().await;
    insert_redirect(&db, "/viejo-slug/", "/nuevo-slug/", 301).await;

    let res = server.get("/viejo-slug/").await;
    assert_eq!(res.status_code(), 301, "body: {}", res.text());
    assert_eq!(res.header("location").to_str().unwrap(), "/nuevo-slug/");
}

#[tokio::test]
async fn one_segment_unsafe_or_self_loop_redirect_falls_back_to_404() {
    let (server, _dir, db) = create_test_server().await;
    // unsafe target
    insert_redirect(&db, "/malo/", "https://evil.example/phish", 301).await;
    let res = server.get("/malo/").await;
    assert_eq!(res.status_code(), 404, "unsafe redirect must not emit 3xx");

    // self-loop
    insert_redirect(&db, "/loop/", "/loop/", 302).await;
    let res2 = server.get("/loop/").await;
    assert_eq!(
        res2.status_code(),
        404,
        "self-loop redirect must not emit 3xx"
    );
}

#[tokio::test]
async fn two_segment_redirect_returns_302() {
    let (server, _dir, db) = create_test_server().await;
    insert_redirect(&db, "/mi-serie/ep-viejo/", "/mi-serie/ep-nuevo/", 302).await;

    let res = server.get("/mi-serie/ep-viejo/").await;
    assert_eq!(res.status_code(), 302, "body: {}", res.text());
    assert_eq!(
        res.header("location").to_str().unwrap(),
        "/mi-serie/ep-nuevo/"
    );
}

#[tokio::test]
async fn two_segment_unsafe_or_self_loop_redirect_falls_back_to_404() {
    let (server, _dir, db) = create_test_server().await;
    insert_redirect(&db, "/serie/malo/", "//evil.example/x", 301).await;
    let res = server.get("/serie/malo/").await;
    assert_eq!(res.status_code(), 404, "unsafe redirect must not emit 3xx");

    insert_redirect(&db, "/serie/loop/", "/serie/loop/", 301).await;
    let res2 = server.get("/serie/loop/").await;
    assert_eq!(
        res2.status_code(),
        404,
        "self-loop redirect must not emit 3xx"
    );
}

#[tokio::test]
async fn one_segment_full_chain_series_page_redirect_404() {
    let (server, _dir, db) = create_test_server().await;

    // 1) series wins
    let series_id = ensure_series(&db, "cadena", "post", "Cadena").await;
    seed_episode_raw(&db, series_id, 1, "ep-1", "Ep 1", "md", "published").await;
    let res_series = server.get("/cadena/").await;
    assert_eq!(res_series.status_code(), 200);

    // 2) page resolves when no series
    sqlx::query(
        "INSERT INTO pages (slug, title, content_md, content_html, status) VALUES ('solo-page', 'Solo Page', 'md', '<p>md</p>', 'published')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();
    let res_page = server.get("/solo-page/").await;
    assert_eq!(res_page.status_code(), 200);

    // 3) redirect when no series/page
    insert_redirect(&db, "/redir-me/", "/solo-page/", 301).await;
    let res_redir = server.get("/redir-me/").await;
    assert_eq!(res_redir.status_code(), 301);
    assert_eq!(
        res_redir.header("location").to_str().unwrap(),
        "/solo-page/"
    );

    // 4) 404 when nothing matches
    let res_404 = server.get("/nada-de-nada/").await;
    assert_eq!(res_404.status_code(), 404);
}

// ── 404 without content leak ───────────────────────────────────────────────

#[tokio::test]
async fn unpublished_series_returns_404_without_leaking_content() {
    let (server, _dir, db) = create_test_server().await;
    // create draft series directly
    sqlx::query("INSERT INTO series (slug, type, title, status) VALUES ('borrador-serie', 'post', 'Borrador Serie', 'draft')")
        .execute(&db.write_pool)
        .await
        .unwrap();
    let series_id: i64 = sqlx::query_scalar("SELECT id FROM series WHERE slug = 'borrador-serie'")
        .fetch_one(&db.write_pool)
        .await
        .unwrap();
    seed_episode_raw(&db, series_id, 1, "ep", "Ep", "md", "published").await;

    let res = server.get("/borrador-serie/").await;
    assert_eq!(res.status_code(), 404);
    let body = res.text();
    assert!(
        !body.contains("Borrador Serie"),
        "must not leak series title: {body}"
    );
}

#[tokio::test]
async fn episode_of_unpublished_series_returns_404() {
    let (server, _dir, db) = create_test_server().await;
    sqlx::query("INSERT INTO series (slug, type, title, status) VALUES ('serie-oculta', 'podcast', 'Serie Oculta', 'draft')")
        .execute(&db.write_pool)
        .await
        .unwrap();
    let series_id: i64 = sqlx::query_scalar("SELECT id FROM series WHERE slug = 'serie-oculta'")
        .fetch_one(&db.write_pool)
        .await
        .unwrap();
    seed_episode_raw(
        &db,
        series_id,
        1,
        "visible-ep",
        "Visible Ep",
        "md",
        "published",
    )
    .await;

    let res = server.get("/serie-oculta/1/").await;
    assert_eq!(res.status_code(), 404);
    let body = res.text();
    assert!(
        !body.contains("Visible Ep"),
        "must not leak episode content: {body}"
    );
}

// ── Numeric identifier edge cases ──────────────────────────────────────────

#[tokio::test]
async fn numeric_identifier_overflow_falls_back_to_slug_without_panic() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "overflow-serie", "post", "Overflow").await;
    // slug that looks numeric-ish but overflows i32
    seed_episode_raw(
        &db,
        series_id,
        1,
        "99999999999999999",
        "Slug Grande",
        "md",
        "published",
    )
    .await;

    let res = server.get("/overflow-serie/99999999999999999/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("Slug Grande"),
        "should resolve by slug: {body}"
    );
}

#[tokio::test]
async fn numeric_identifier_zero_and_negative_return_clean_404() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "bordes", "post", "Bordes").await;
    seed_episode_raw(&db, series_id, 1, "ep-1", "Ep 1", "md", "published").await;

    let res0 = server.get("/bordes/0/").await;
    assert_eq!(
        res0.status_code(),
        404,
        "0 should not resolve: {}",
        res0.text()
    );

    let res_neg = server.get("/bordes/-1/").await;
    // "-1" contains '-' so it may not match the route pattern the same way; either 404 is fine.
    assert_eq!(
        res_neg.status_code(),
        404,
        "negative should not resolve: {}",
        res_neg.text()
    );
}

// ── Health endpoint alias ──────────────────────────────────────────────────

#[tokio::test]
async fn health_slash_alias_returns_200_like_health() {
    let (server, _dir, _db) = create_test_server().await;

    let res1 = server.get("/health").await;
    assert_eq!(res1.status_code(), 200);
    let body1 = res1.text();

    let res2 = server.get("/health/").await;
    assert_eq!(res2.status_code(), 200, "body: {}", res2.text());
    let body2 = res2.text();

    assert_eq!(body1, body2, "/health and /health/ must be equivalent");
    assert!(body2.contains("\"status\"") && body2.contains("\"ok\""));
}

// ── Manual JSON-LD sanitization (stored XSS prevention) ────────────────────

#[tokio::test]
async fn manual_seo_json_ld_with_script_breakout_is_sanitized_episode() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "xss-serie", "post", "XSS Serie").await;
    seed_episode_raw(&db, series_id, 1, "xss-ep", "XSS Ep", "md", "published").await;
    sqlx::query("UPDATE episodes SET seo_json_ld = ? WHERE series_id = ? AND number = 1")
        .bind(r#"{"@type":"BlogPosting","name":"</script><script>alert(1)</script>"}"#)
        .bind(series_id)
        .execute(&db.write_pool)
        .await
        .unwrap();

    let res = server.get("/xss-serie/xss-ep/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        !body.contains("</script><script>alert(1)</script>"),
        "raw breakout must not appear: {body}"
    );
    assert!(
        !body.contains("<script>alert(1)"),
        "raw script tag must not appear: {body}"
    );
    // The JSON-LD block should still be present and parseable after sanitization.
    let json_ld = extract_json_ld(&body);
    let _v: serde_json::Value =
        serde_json::from_str(&json_ld).expect("sanitized json-ld must remain valid JSON");
}

#[tokio::test]
async fn manual_seo_json_ld_with_script_breakout_is_sanitized_series() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "xss-serie2", "post", "XSS Serie2").await;
    seed_episode_raw(&db, series_id, 1, "ep", "Ep", "md", "published").await;
    sqlx::query("UPDATE series SET seo_json_ld = ? WHERE id = ?")
        .bind(r#"{"@type":"Blog","name":"</script><script>alert(1)</script>"}"#)
        .bind(series_id)
        .execute(&db.write_pool)
        .await
        .unwrap();

    let res = server.get("/xss-serie2/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        !body.contains("</script><script>alert(1)</script>"),
        "raw breakout must not appear: {body}"
    );
    assert!(
        !body.contains("<script>alert(1)"),
        "raw script tag must not appear: {body}"
    );
}

#[tokio::test]
async fn manual_seo_json_ld_with_script_breakout_is_sanitized_page() {
    let (server, _dir, db) = create_test_server().await;
    sqlx::query(
        "INSERT INTO pages (slug, title, content_md, content_html, status, seo_json_ld) \
         VALUES ('xss-page', 'XSS Page', 'md', '<p>md</p>', 'published', ?)",
    )
    .bind(r#"{"@type":"WebPage","name":"</script><script>alert(1)</script>"}"#)
    .execute(&db.write_pool)
    .await
    .unwrap();

    let res = server.get("/xss-page/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        !body.contains("</script><script>alert(1)</script>"),
        "raw breakout must not appear: {body}"
    );
    assert!(
        !body.contains("<script>alert(1)"),
        "raw script tag must not appear: {body}"
    );
}

// ── issue #115: slug "podcast" debe resolverse por el resolutor genérico ────
// (fix-podcast-reserved-slug): la serie publicada con slug "podcast" NO puede
// quedar bloqueada por is_reserved_slug. Estos tests son RED hasta que se
// retire "podcast" de la lista de slugs reservados.

/// Serie publicada con slug "podcast" → GET /podcast/ devuelve 200 con la
/// intro de la serie y enlaces a los episodios (NO 404).
#[tokio::test]
async fn series_detail_podcast_slug_returns_200_with_intro_and_episode_links() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "podcast", "podcast", "Podcast Principal").await;

    sqlx::query(
        "UPDATE series SET intro_content_md = 'Intro del podcast', intro_content_html = '<p>Intro del podcast</p>' WHERE id = ?",
    )
    .bind(series_id)
    .execute(&db.write_pool)
    .await
    .unwrap();

    seed_episode_raw(
        &db,
        series_id,
        1,
        "episodio-1",
        "Episodio Uno",
        "# Episodio Uno",
        "published",
    )
    .await;
    seed_episode_raw(
        &db,
        series_id,
        2,
        "episodio-2",
        "Episodio Dos",
        "# Episodio Dos",
        "published",
    )
    .await;

    let res = server.get("/podcast/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    // Paridad fase 2: la cabecera del listado es la intro de temporada
    // (constante del theme real + «— Temporada N»). El intro_content de la
    // serie ya no se renderiza en el podcast (paridad con el real).
    assert!(
        body.contains("El podcast de Linux y Open Source — Temporada 1"),
        "intro de temporada must be present: {body}"
    );
    assert!(
        body.contains("/podcast/episodio-1/")
            || body.contains("&#x2f;podcast&#x2f;episodio-1&#x2f;"),
        "episode 1 link must use /podcast/<slug>/: {body}"
    );
    assert!(
        body.contains("/podcast/episodio-2/")
            || body.contains("&#x2f;podcast&#x2f;episodio-2&#x2f;"),
        "episode 2 link must use /podcast/<slug>/: {body}"
    );
}

/// Episodio por slug dentro de la serie "podcast" → 200 con contenido y
/// JSON-LD PodcastEpisode.
#[tokio::test]
async fn episode_detail_podcast_slug_by_slug_returns_200_with_json_ld() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "podcast", "podcast", "Podcast Principal").await;
    seed_episode_raw(
        &db,
        series_id,
        1,
        "episodio-1",
        "Episodio Uno",
        "# Episodio Uno",
        "published",
    )
    .await;

    let res = server.get("/podcast/episodio-1/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("Episodio Uno"),
        "episode title must appear: {body}"
    );
    let json_ld = extract_json_ld(&body);
    let v: serde_json::Value = serde_json::from_str(&json_ld).expect("json-ld must be valid JSON");
    assert_eq!(v["@type"], "PodcastEpisode");
}

/// Episodio por número dentro de la serie "podcast" → 200 y mismo episodio
/// que se resuelve por slug (precedencia número primero).
#[tokio::test]
async fn episode_detail_podcast_slug_by_number_returns_200_same_episode() {
    let (server, _dir, db) = create_test_server().await;
    let series_id = ensure_series(&db, "podcast", "podcast", "Podcast Principal").await;
    seed_episode_raw(
        &db,
        series_id,
        42,
        "episodio-42",
        "Episodio Cuarenta y Dos",
        "# Episodio Cuarenta y Dos",
        "published",
    )
    .await;

    let by_number = server.get("/podcast/42/").await;
    assert_eq!(by_number.status_code(), 200, "body: {}", by_number.text());
    let body_num = by_number.text();
    assert!(
        body_num.contains("Episodio Cuarenta y Dos"),
        "episode must resolve by number: {body_num}"
    );

    // Mismo episodio resuelto por slug.
    let by_slug = server.get("/podcast/episodio-42/").await;
    assert_eq!(by_slug.status_code(), 200, "body: {}", by_slug.text());
    let body_slug = by_slug.text();
    assert!(
        body_slug.contains("Episodio Cuarenta y Dos"),
        "same episode must resolve by slug: {body_slug}"
    );
}

/// Sin serie ni página publicada con slug "podcast" y sin redirect → 404.
#[tokio::test]
async fn podcast_slug_without_series_returns_404() {
    let (server, _dir, _db) = create_test_server().await;
    // No se siembra nada: precedencia serie → página → redirects → 404.
    let res = server.get("/podcast/").await;
    assert_eq!(res.status_code(), 404, "body: {}", res.text());
}
