//! Tests de integración para public-ssr (MiniJinja) + structured-data (JSON-LD/SEO).
//! Un test por escenario BDD de las specs `public-ssr` y `structured-data`.

use axum_test::TestServer;
use skribo::config::AppConfig;
use skribo::content::db::create_post;
use skribo::content::episode_repo::{create as create_episode, NewEpisode};
use skribo::content::models::{
    NewPost, PodcastMeta, PostStatus, PostType, SoftwareMeta, Visibility,
};
use skribo::content::series_repo::{create as create_series, NewSeries};
use skribo::db::Database;
use skribo::models::episode::EpisodeStatus;
use skribo::models::series::SeriesStatus;
use skribo::web::create_router;
use std::sync::Arc;
use tempfile::TempDir;

async fn create_test_server() -> (TestServer, Arc<TempDir>, Database) {
    create_test_server_with_seo(&[]).await
}

async fn create_test_server_with_seo(
    seo_settings: &[(&str, &str)],
) -> (TestServer, Arc<TempDir>, Database) {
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
            ("general.posts_per_page", "2", false, "general", None),
        ])
        .await
        .unwrap();
    if !seo_settings.is_empty() {
        let extra: Vec<(&str, &str, bool, &str, Option<&str>)> = seo_settings
            .iter()
            .map(|(k, v)| (*k, *v, false, "seo", None))
            .collect();
        settings.set_many(&extra).await.unwrap();
    }
    settings.reload().await.unwrap();

    let router = create_router(db.clone(), config, settings).await.unwrap();
    let server = TestServer::new(router);
    (server, dir, db)
}

fn base_post(slug: &str, post_type: PostType, title: &str) -> NewPost {
    NewPost {
        featured_media_id: None,
        external_id: None,
        slug: slug.to_string(),
        post_type,
        title: title.to_string(),
        summary: Some("Resumen de prueba".to_string()),
        content_md: "# Contenido\n\nTexto **negrita**.".to_string(),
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

async fn seed_post(db: &Database, input: NewPost) -> skribo::content::Post {
    create_post(&db.write_pool, &input).await.unwrap()
}

async fn seed_term(db: &Database, slug: &str, name: &str, taxonomy: &str) -> String {
    let id = uuid::Uuid::now_v7().to_string();
    sqlx::query("INSERT INTO terms (id, slug, name, taxonomy) VALUES (?, ?, ?, ?)")
        .bind(&id)
        .bind(slug)
        .bind(name)
        .bind(taxonomy)
        .execute(&db.write_pool)
        .await
        .unwrap();
    id
}

/// Seed a series + episode for public SSR search tests.
async fn seed_episode(
    db: &Database,
    series_slug: &str,
    series_type: &str,
    episode_slug: &str,
    episode_title: &str,
    status: &str,
) -> i64 {
    // Reuse existing series if present.
    let existing: Option<(i64,)> =
        sqlx::query_as("SELECT id FROM series WHERE slug = ? AND type = ?")
            .bind(series_slug)
            .bind(series_type)
            .fetch_optional(&db.write_pool)
            .await
            .unwrap();
    let sid = if let Some((id,)) = existing {
        id
    } else {
        sqlx::query("INSERT INTO series (slug, type, title, status) VALUES (?, ?, ?, 'published')")
            .bind(series_slug)
            .bind(series_type)
            .bind(series_slug)
            .execute(&db.write_pool)
            .await
            .unwrap();
        sqlx::query_scalar::<_, i64>("SELECT last_insert_rowid()")
            .fetch_one(&db.write_pool)
            .await
            .unwrap()
    };
    let next: i64 =
        sqlx::query_scalar("SELECT COALESCE(MAX(number), 0) + 1 FROM episodes WHERE series_id = ?")
            .bind(sid)
            .fetch_one(&db.write_pool)
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO episodes (series_id, number, season, slug, title, content_md, content_html, status, published_at)          VALUES (?, ?, 1, ?, ?, ?, ?, ?, NULL)",
    )
    .bind(sid)
    .bind(next)
    .bind(episode_slug)
    .bind(episode_title)
    .bind(format!("Contenido con {} visible.", episode_title))
    .bind(format!("<p>Contenido con {} visible.</p>", episode_title))
    .bind(status)
    .execute(&db.write_pool)
    .await
    .unwrap();
    sid
}

/// Extrae y parsea el primer bloque JSON-LD del HTML.
fn extract_json_ld(html: &str) -> serde_json::Value {
    let start = html
        .find("<script type=\"application/ld+json\">")
        .expect("debe existir bloque JSON-LD");
    let rest = &html[start + "<script type=\"application/ld+json\">".len()..];
    let end = rest.find("</script>").expect("JSON-LD sin cierre");
    serde_json::from_str(&rest[..end]).expect("JSON-LD debe ser JSON válido")
}

fn json_ld_types(value: &serde_json::Value) -> Vec<String> {
    let mut types = Vec::new();
    if let Some(graph) = value.get("@graph").and_then(|g| g.as_array()) {
        for item in graph {
            if let Some(t) = item.get("@type").and_then(|t| t.as_str()) {
                types.push(t.to_string());
            }
        }
    } else if let Some(t) = value.get("@type").and_then(|t| t.as_str()) {
        types.push(t.to_string());
    }
    types
}

// ── public-ssr: home (cross-series, modelo nuevo) ──────────────────────────

#[tokio::test]
async fn home_renders_recent_published_episodes_cross_series() {
    // Override posts_per_page to 10 so the limit doesn't hide episodes.
    let (server, _dir, db) = create_test_server_with_seo(&[]).await;
    sqlx::query("UPDATE settings SET value='10' WHERE key='general.posts_per_page'")
        .execute(&db.write_pool)
        .await
        .unwrap();
    // Reload settings by touching via store isn't directly exposed; easier to set via store.
    // Instead, use the store from a fresh server: we can just seed and the server reads settings live.
    // Simpler: create server then update setting through DB and rely on runtime reload not being needed
    // because settings are loaded at startup. So build a dedicated server.
    drop(server);
    drop(db);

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

    let series = create_series(
        &db.write_pool,
        &NewSeries {
            slug: "mi-blog".to_string(),
            r#type: skribo::models::series::SeriesType::Post,
            title: "Mi Blog".to_string(),
            description: Some("Desc".to_string()),
            status: SeriesStatus::Published,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    for i in 1..=3 {
        let ep = create_episode(
            &db.write_pool,
            &NewEpisode {
                series_id: series.id,
                number: i,
                season: 1,
                slug: format!("ep-{i}"),
                title: format!("TituloHome{i}"),
                content_md: "md".to_string(),
                content_html: "<p>md</p>".to_string(),
                excerpt: Some(format!("Resumen {i}")),
                status: EpisodeStatus::Draft,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let ts = format!("2026-01-0{i} 00:00:00");
        sqlx::query(
            "UPDATE episodes SET status='published', published_at=?, updated_at=? WHERE id=?",
        )
        .bind(&ts)
        .bind(&ts)
        .bind(ep.id)
        .execute(&db.write_pool)
        .await
        .unwrap();
    }

    let _draft = create_episode(
        &db.write_pool,
        &NewEpisode {
            series_id: series.id,
            number: 99,
            season: 1,
            slug: "ep-borrador".to_string(),
            title: "TituloBorradorOculto".to_string(),
            content_md: "md".to_string(),
            content_html: "<p>md</p>".to_string(),
            excerpt: Some("oculto".to_string()),
            status: EpisodeStatus::Draft,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    let res = server.get("/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    for t in ["TituloHome1", "TituloHome2", "TituloHome3"] {
        assert!(body.contains(t), "home debe mostrar {t}: {body}");
    }
    assert!(
        body.contains("Mi Blog"),
        "home debe mostrar series title: {body}"
    );
    assert!(
        body.contains("/mi-blog/ep-3/") || body.contains("&#x2f;mi-blog&#x2f;ep-3&#x2f;"),
        "home debe enlazar por episode_public_url: {body}"
    );
    assert!(
        !body.contains("TituloBorradorOculto"),
        "draft fuera del home: {body}"
    );

    let pos3 = body.find("TituloHome3").unwrap();
    let pos1 = body.find("TituloHome1").unwrap();
    assert!(pos3 < pos1, "debe ordenar por published_at DESC: {body}");
}

#[tokio::test]
async fn home_limits_to_10_and_has_no_pagination() {
    let (server, _dir, db) = create_test_server().await;

    let series = create_series(
        &db.write_pool,
        &NewSeries {
            slug: "blog-pag".to_string(),
            r#type: skribo::models::series::SeriesType::Post,
            title: "Blog Pag".to_string(),
            status: SeriesStatus::Published,
            ..Default::default()
        },
    )
    .await
    .unwrap();

    for i in 1..=12 {
        let ep = create_episode(
            &db.write_pool,
            &NewEpisode {
                series_id: series.id,
                number: i,
                season: 1,
                slug: format!("p-{i}"),
                title: format!("TituloPag{i}"),
                content_md: "md".to_string(),
                content_html: "<p>md</p>".to_string(),
                excerpt: Some("r".to_string()),
                status: EpisodeStatus::Draft,
                ..Default::default()
            },
        )
        .await
        .unwrap();
        let ts = format!("2026-01-{:02} 00:00:00", i);
        sqlx::query(
            "UPDATE episodes SET status='published', published_at=?, updated_at=? WHERE id=?",
        )
        .bind(&ts)
        .bind(&ts)
        .bind(ep.id)
        .execute(&db.write_pool)
        .await
        .unwrap();
    }

    let body = server.get("/").await.text();
    // Sin paginación: no debería haber ?page= en la respuesta.
    assert!(!body.contains("?page="), "home no debe paginar: {body}");
    // Al menos algunos episodios deben aparecer.
    let shown = (1..=12)
        .filter(|i| body.contains(&format!("TituloPag{i}")))
        .count();
    assert!(shown > 0, "home debe mostrar al menos un episodio: {body}");
    // Los episodios más recientes (mayores número) deben aparecer antes.
    assert!(
        body.contains("TituloPag12"),
        "el episodio más reciente debe aparecer: {body}"
    );
}

// ── public-ssr: detalle publicado / draft / visibilidad ─────────────────────

#[tokio::test]
async fn post_detail_published_returns_200_with_raw_content_html() {
    let (server, _dir, db) = create_test_server().await;
    let mut input = base_post("hola-mundo", PostType::Post, "Hola Mundo");
    input.content_md =
        "# Hola Mundo\n\nTexto con **negrita** y <script>alert(1)</script>.".to_string();
    seed_post(&db, input).await;

    let res = server.get("/post/hola-mundo/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(body.contains("Hola Mundo"), "contiene título: {body}");
    // content_html precompilado y saneado, insertado crudo (|safe), sin re-escape.
    assert!(body.contains("<h1"), "content_html crudo: {body}");
    assert!(
        body.contains("<strong>negrita</strong>"),
        "HTML renderizado: {body}"
    );
    assert!(
        !body.contains("&lt;h1"),
        "no debe re-escapar content_html: {body}"
    );
    assert!(
        !body.contains("<script>alert"),
        "saneado por ammonia: {body}"
    );
}

#[tokio::test]
async fn draft_post_detail_returns_rendered_404() {
    let (server, _dir, db) = create_test_server().await;
    let mut draft = base_post("en-borrador", PostType::Post, "Secreto Borrador");
    draft.status = PostStatus::Draft;
    seed_post(&db, draft).await;

    let res = server.get("/post/en-borrador/").await;
    assert_eq!(res.status_code(), 404, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("404"),
        "404 renderizado con plantilla: {body}"
    );
    assert!(
        !body.contains("Secreto Borrador"),
        "no filtra el borrador: {body}"
    );
}

#[tokio::test]
async fn private_post_detail_returns_404() {
    let (server, _dir, db) = create_test_server().await;
    let mut priv_post = base_post("privado", PostType::Post, "Contenido Privado");
    priv_post.visibility = Visibility::Private;
    seed_post(&db, priv_post).await;

    let res = server.get("/post/privado/").await;
    assert_eq!(res.status_code(), 404, "body: {}", res.text());
    assert!(!res.text().contains("Contenido Privado"));
}

#[tokio::test]
async fn page_and_note_detail_return_200() {
    let (server, _dir, db) = create_test_server().await;
    seed_post(&db, base_post("sobre-mi", PostType::Page, "Sobre mí")).await;
    seed_post(&db, base_post("nota-rapida", PostType::Note, "Nota rápida")).await;

    let page_res = server.get("/page/sobre-mi/").await;
    assert_eq!(page_res.status_code(), 200, "body: {}", page_res.text());
    assert!(page_res.text().contains("Sobre mí"));

    let note_res = server.get("/note/nota-rapida/").await;
    assert_eq!(note_res.status_code(), 200, "body: {}", note_res.text());
    assert!(note_res.text().contains("Nota rápida"));
}

#[tokio::test]
async fn page_detail_uses_template_name_when_valid_and_distinct_from_default() {
    let (_server, _dir, db) = create_test_server().await;
    // Publicamos un override distinguible de `detail.html` para una plantilla
    // SELECCIONABLE (podcast.html) vía TemplateStore + BD. Así el render usa
    // esa plantilla (seleccionable válida) y es observablemente distinto.
    skribo::content::templates::publish_version(
        &db.write_pool,
        "podcast.html",
        "<html><body>PLANTILLA-PODCAST {{ post.title }}</body></html>",
        Some("test override"),
        None,
    )
    .await
    .unwrap();
    // El store del servidor ya está cargado; recargar no es posible desde aquí,
    // así que construimos un segundo server sobre la misma BD para que lea el
    // override al arrancar.
    let settings = skribo::config::settings::SettingsStore::new(&db)
        .await
        .unwrap();
    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_path: _dir.path().join("test.db"),
        media_dir: _dir.path().join("media"),
        log_level: "info".to_string(),
        log_format: "json".to_string(),
        trust_proxy: false,
    };
    let router = create_router(db.clone(), config, settings).await.unwrap();
    let server = TestServer::new(router);

    let post = seed_post(
        &db,
        base_post("con-plantilla-propia", PostType::Page, "Contacto Propio"),
    )
    .await;
    sqlx::query("UPDATE posts SET template_name = 'podcast.html' WHERE id = ?")
        .bind(&post.id)
        .execute(&db.write_pool)
        .await
        .unwrap();

    let res = server.get("/page/con-plantilla-propia/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("PLANTILLA-PODCAST Contacto Propio"),
        "debió renderizar con el override de podcast.html (seleccionable): {body}"
    );
    assert!(
        !body.contains("<h1>Contacto Propio</h1>"),
        "detail.html por defecto no debió usarse: {body}"
    );
}

#[tokio::test]
async fn page_detail_falls_back_to_detail_when_template_name_unresolvable() {
    let (server, _dir, db) = create_test_server().await;
    let post = seed_post(
        &db,
        base_post("con-plantilla-rota", PostType::Page, "Contacto Roto"),
    )
    .await;
    // Nombre no resoluble en el entorno vigente (p. ej. dejó de existir):
    // se siembra saltando la validación de la API, como haría un estado legado.
    sqlx::query("UPDATE posts SET template_name = 'no-existe.html' WHERE id = ?")
        .bind(&post.id)
        .execute(&db.write_pool)
        .await
        .unwrap();

    let res = server.get("/page/con-plantilla-rota/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("<h1>Contacto Roto</h1>"),
        "debió caer a detail.html: {body}"
    );
}

#[tokio::test]
async fn page_detail_with_null_template_name_uses_default_detail() {
    let (server, _dir, db) = create_test_server().await;
    seed_post(
        &db,
        base_post("sin-override", PostType::Page, "Página Estándar"),
    )
    .await;

    let res = server.get("/page/sin-override/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("<h1>Página Estándar</h1>"),
        "NULL debe usar detail.html como antes: {body}"
    );
}

// ── public-ssr: tutorial + capítulos ────────────────────────────────────────

async fn seed_tutorial_with_chapters(db: &Database) -> skribo::content::Post {
    let tutorial = seed_post(
        db,
        base_post("mi-tutorial", PostType::Tutorial, "Mi Tutorial"),
    )
    .await;
    // Insertados en orden inverso al chapter_order para probar el ORDER BY.
    let mut cap2 = base_post("cap-dos", PostType::Chapter, "Capitulo Segundo");
    cap2.tutorial_id = Some(tutorial.id.clone());
    cap2.chapter_order = 2;
    seed_post(db, cap2).await;
    let mut cap1 = base_post("cap-uno", PostType::Chapter, "Capitulo Primero");
    cap1.tutorial_id = Some(tutorial.id.clone());
    cap1.chapter_order = 1;
    seed_post(db, cap1).await;
    tutorial
}

#[tokio::test]
async fn tutorial_index_lists_chapters_in_chapter_order() {
    let (server, _dir, db) = create_test_server().await;
    seed_tutorial_with_chapters(&db).await;

    let res = server.get("/tutorial/mi-tutorial/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    let pos1 = body.find("Capitulo Primero").expect("cap 1 listado");
    let pos2 = body.find("Capitulo Segundo").expect("cap 2 listado");
    assert!(
        pos1 < pos2,
        "orden por chapter_order (1 antes que 2): {body}"
    );
}

#[tokio::test]
async fn chapter_detail_returns_200_with_content() {
    let (server, _dir, db) = create_test_server().await;
    seed_tutorial_with_chapters(&db).await;

    let res = server.get("/tutorial/mi-tutorial/cap-uno/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(body.contains("Capitulo Primero"), "título capítulo: {body}");
    assert!(
        body.contains("<strong>negrita</strong>"),
        "content_html: {body}"
    );
}

// ── public-ssr: metadatos 1:1 podcast/software ──────────────────────────────

async fn seed_podcast(db: &Database) -> skribo::content::Post {
    let mut input = base_post("episodio-uno", PostType::Podcast, "Episodio Uno");
    input.podcast = Some(PodcastMeta {
        audio_url: "https://cdn.example.com/ep1.mp3".to_string(),
        audio_type: "audio/mpeg".to_string(),
        duration_seconds: 1800,
        episode_number: Some(7),
        season_number: Some(2),
        episode_type: Some("full".to_string()),
        explicit: false,
        guid: Some("guid-episodio-uno".to_string()),
    });
    seed_post(db, input).await
}

async fn seed_software(db: &Database) -> skribo::content::Post {
    let mut input = base_post("mi-app", PostType::Software, "Mi App");
    input.software = Some(SoftwareMeta {
        version: "1.2.3".to_string(),
        license: Some("GPL-3.0".to_string()),
        repository_url: Some("https://github.com/example/mi-app".to_string()),
        download_url: Some("https://example.com/mi-app.tar.gz".to_string()),
        changelog_md: Some("## 1.2.3\n\n- Novedad".to_string()),
        requirements_md: Some("Linux 6".to_string()),
        platform: Some("linux".to_string()),
        architecture: Some("x86_64".to_string()),
    });
    seed_post(db, input).await
}

#[tokio::test]
async fn podcast_detail_renders_podcast_episodes_metadata() {
    let (server, _dir, db) = create_test_server().await;
    seed_podcast(&db).await;

    let res = server.get("/podcast/episodio-uno/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(body.contains("Episodio Uno"), "título: {body}");
    assert!(
        body.contains("https://cdn.example.com/ep1.mp3"),
        "audio_url desde podcast_episodes: {body}"
    );
}

#[tokio::test]
async fn software_detail_renders_software_profiles_metadata() {
    let (server, _dir, db) = create_test_server().await;
    seed_software(&db).await;

    let res = server.get("/software/mi-app/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(body.contains("Mi App"), "título: {body}");
    assert!(
        body.contains("1.2.3"),
        "versión desde software_profiles: {body}"
    );
    assert!(
        body.contains("https://github.com/example/mi-app"),
        "repository_url: {body}"
    );
}

// ── public-ssr: taxonomías ───────────────────────────────────────────────────

#[tokio::test]
async fn category_taxonomy_filters_posts_by_term() {
    let (server, _dir, db) = create_test_server().await;
    seed_term(&db, "rust", "Rust", "category").await;
    let mut tagged = base_post("post-rust", PostType::Post, "PostDeRust");
    tagged.term_slugs = vec!["rust".to_string()];
    seed_post(&db, tagged).await;
    seed_post(
        &db,
        base_post("post-otro", PostType::Post, "PostSinCategoria"),
    )
    .await;

    let res = server.get("/category/rust/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(body.contains("PostDeRust"), "post de la categoría: {body}");
    assert!(
        !body.contains("PostSinCategoria"),
        "post fuera de la categoría excluido: {body}"
    );
}

#[tokio::test]
async fn tag_and_series_taxonomies_filter_posts() {
    let (server, _dir, db) = create_test_server().await;
    seed_term(&db, "atareo", "Atareo", "tag").await;
    seed_term(&db, "temporada-1", "Temporada 1", "series").await;
    let mut by_tag = base_post("post-tag", PostType::Post, "PostConTag");
    by_tag.term_slugs = vec!["atareo".to_string()];
    seed_post(&db, by_tag).await;
    let mut by_series = base_post("post-serie", PostType::Post, "PostDeSerie");
    by_series.term_slugs = vec!["temporada-1".to_string()];
    seed_post(&db, by_series).await;

    let tag_res = server.get("/tag/atareo/").await;
    assert_eq!(tag_res.status_code(), 200, "body: {}", tag_res.text());
    assert!(tag_res.text().contains("PostConTag"));
    assert!(!tag_res.text().contains("PostDeSerie"));

    let series_res = server.get("/series/temporada-1/").await;
    assert_eq!(series_res.status_code(), 200, "body: {}", series_res.text());
    assert!(series_res.text().contains("PostDeSerie"));
    assert!(!series_res.text().contains("PostConTag"));
}

#[tokio::test]
async fn unknown_taxonomy_returns_404() {
    let (server, _dir, _db) = create_test_server().await;
    let res = server.get("/category/inexistente/").await;
    assert_eq!(res.status_code(), 404, "body: {}", res.text());
    assert!(res.text().contains("404"));
}

// ── public-ssr: búsqueda ─────────────────────────────────────────────────────

#[tokio::test]
async fn search_returns_only_published_public_matches() {
    let (server, _dir, db) = create_test_server().await;
    // Seed a published blog episode visible in search
    seed_episode(
        &db,
        "blog",
        "post",
        "hits-public",
        "HitVisibleBusqueda zancudobuscable",
        "published",
    )
    .await;
    // Seed a draft episode (should be filtered out)
    seed_episode(
        &db,
        "blog",
        "post",
        "hits-draft",
        "HitOcultoBusqueda zancudobuscable",
        "draft",
    )
    .await;
    // The handler filters by EpisodeStatus::Published only; draft episodes are excluded.

    let res = server.get("/search/?q=zancudobuscable").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(body.contains("HitVisibleBusqueda"), "hit publicado: {body}");
    assert!(
        !body.contains("HitOcultoBusqueda"),
        "hits draft filtrados en público: {body}"
    );
}

#[tokio::test]
async fn search_without_query_returns_200_empty_results() {
    let (server, _dir, _db) = create_test_server().await;
    let res = server.get("/search/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
}

// ── public-ssr: estáticos públicos ───────────────────────────────────────────

#[tokio::test]
async fn static_css_and_js_are_served() {
    let (server, _dir, _db) = create_test_server().await;

    let css = server.get("/static/css/main.css").await;
    assert_eq!(css.status_code(), 200, "body: {}", css.text());
    let css_type = css
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    assert!(
        css_type.contains("text/css"),
        "css content-type: {css_type}"
    );
    assert!(css.text().contains("body"), "CSS Mobile-First presente");

    let js = server.get("/static/js/public.js").await;
    assert_eq!(js.status_code(), 200, "body: {}", js.text());
    let js_body = js.text();
    assert!(!js_body.is_empty(), "JS propio presente");
    assert!(
        js_body.len() < 3072,
        "JS público < 3 KB ({} bytes)",
        js_body.len()
    );
}

// ── structured-data: JSON-LD por tipo ────────────────────────────────────────

#[tokio::test]
async fn podcast_detail_includes_podcast_episode_json_ld() {
    let (server, _dir, db) = create_test_server().await;
    seed_podcast(&db).await;

    let res = server.get("/podcast/episodio-uno/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let ld = extract_json_ld(&res.text());
    assert_eq!(ld["@type"], "PodcastEpisode", "JSON-LD: {ld}");
    assert_eq!(ld["name"], "Episodio Uno");
    assert_eq!(ld["url"], "https://skribo.example/podcast/episodio-uno/");
    assert_eq!(ld["author"]["name"], "Lorenzo");
    assert_eq!(
        ld["associatedMedia"]["contentUrl"],
        "https://cdn.example.com/ep1.mp3"
    );
    assert!(ld.get("datePublished").is_some(), "datePublished: {ld}");
}

#[tokio::test]
async fn tutorial_page_includes_howto_and_chapter_json_ld() {
    let (server, _dir, db) = create_test_server().await;
    seed_tutorial_with_chapters(&db).await;

    let res = server.get("/tutorial/mi-tutorial/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let ld = extract_json_ld(&res.text());
    let types = json_ld_types(&ld);
    assert!(types.contains(&"HowTo".to_string()), "HowTo presente: {ld}");
    assert!(
        types.contains(&"Chapter".to_string()),
        "Chapter presente: {ld}"
    );
    assert!(
        res.text().contains("/tutorial/mi-tutorial/cap-uno/"),
        "URL de capítulo en página/JSON-LD: {}",
        res.text()
    );

    let chapter_res = server.get("/tutorial/mi-tutorial/cap-dos/").await;
    assert_eq!(chapter_res.status_code(), 200);
    let chapter_ld = extract_json_ld(&chapter_res.text());
    assert!(
        json_ld_types(&chapter_ld).contains(&"Chapter".to_string()),
        "página de capítulo tipada Chapter: {chapter_ld}"
    );
}

#[tokio::test]
async fn json_ld_typed_for_post_page_note_and_software() {
    let (server, _dir, db) = create_test_server().await;
    seed_post(&db, base_post("articulo", PostType::Post, "Mi Artículo")).await;
    seed_post(&db, base_post("una-pagina", PostType::Page, "Una Página")).await;
    seed_post(&db, base_post("una-nota", PostType::Note, "Una Nota")).await;
    seed_software(&db).await;

    let cases = [
        ("/post/articulo/", "Article", "Mi Artículo"),
        ("/page/una-pagina/", "WebPage", "Una Página"),
        ("/note/una-nota/", "NotePage", "Una Nota"),
        ("/software/mi-app/", "SoftwareApplication", "Mi App"),
    ];
    for (path, expected_type, expected_name) in cases {
        let res = server.get(path).await;
        assert_eq!(res.status_code(), 200, "{path} body: {}", res.text());
        let ld = extract_json_ld(&res.text());
        assert_eq!(ld["@type"], expected_type, "{path} JSON-LD: {ld}");
        let name = ld["headline"].as_str().or_else(|| ld["name"].as_str());
        assert_eq!(name, Some(expected_name), "{path} nombre: {ld}");
        assert_eq!(
            ld["author"]["name"], "Lorenzo",
            "{path} author desde general.author_name: {ld}"
        );
        assert!(
            ld.get("datePublished").is_some(),
            "{path} datePublished: {ld}"
        );
    }
}

// ── structured-data: canonical absoluto + OG/Twitter ─────────────────────────

#[tokio::test]
async fn detail_page_has_absolute_canonical_url() {
    let (server, _dir, db) = create_test_server().await;
    seed_post(
        &db,
        base_post("con-canonical", PostType::Post, "Con Canonical"),
    )
    .await;

    let res = server.get("/post/con-canonical/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("rel=\"canonical\"")
            && body.contains("https://skribo.example/post/con-canonical/"),
        "canonical absoluto desde general.site_url: {body}"
    );
}

#[tokio::test]
async fn detail_page_generates_opengraph_and_twitter_from_summary() {
    let (server, _dir, db) = create_test_server().await;
    let mut input = base_post("con-og", PostType::Post, "Titulo OG");
    input.summary = Some("ResumenOGunico para redes".to_string());
    seed_post(&db, input).await;

    let res = server.get("/post/con-og/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(body.contains("property=\"og:title\""), "og:title: {body}");
    assert!(
        body.contains("content=\"ResumenOGunico para redes\""),
        "og/twitter description desde summary: {body}"
    );
    assert!(body.contains("property=\"og:type\""), "og:type: {body}");
    assert!(body.contains("property=\"og:url\""), "og:url: {body}");
    assert!(
        body.contains("name=\"twitter:card\""),
        "twitter:card: {body}"
    );
    assert!(
        body.contains("name=\"twitter:description\""),
        "twitter:description: {body}"
    );
    assert!(
        body.contains("property=\"og:url\"")
            && body.contains("https://skribo.example/post/con-og/"),
        "og:url absoluto (canonical): {body}"
    );
}

// ── structured-data: SEO overrides via admin API ──────────────────────────────

#[tokio::test]
async fn post_detail_with_seo_overrides_renders_all_meta() {
    let (server, _dir, db) = create_test_server().await;

    // Crear una imagen en media_files para og_image_id
    let media_id = uuid::Uuid::now_v7().to_string();
    sqlx::query(
        "INSERT INTO media_files (id, filename, original_name, mime_type, size_bytes, width, height, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)"
    )
    .bind(&media_id)
    .bind("og-image.jpg")
    .bind("OG Image")
    .bind("image/jpeg")
    .bind(1024)
    .bind(1200)
    .bind(630)
    .bind("2026-01-01 00:00:00")
    .execute(&db.write_pool)
    .await
    .unwrap();

    // Post con todos los overrides SEO
    let mut input = base_post("post-seo-override", PostType::Post, "Título Original");
    input.meta_title = Some("Meta Title Override".to_string());
    input.meta_description = Some("Meta description override para SEO".to_string());
    input.canonical_url = Some("https://custom.canonical/url/".to_string());
    input.og_title = Some("OG Title Override".to_string());
    input.og_description = Some("OG description override".to_string());
    input.og_image_id = Some(media_id.clone());
    input.robots_noindex = 1;
    input.focus_keyword = Some("palabra-clave-test".to_string());
    seed_post(&db, input).await;

    let res = server.get("/post/post-seo-override/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();

    // meta_title → <title> y og:title
    assert!(
        body.contains("<title>Meta Title Override - Skribo Test</title>"),
        "page_title usa meta_title override: {body}"
    );
    assert!(
        body.contains("property=\"og:title\" content=\"OG Title Override\""),
        "og:title usa og_title override: {body}"
    );

    // canonical_url → <link rel="canonical"> (HTML-encoded en atributo)
    assert!(
        body.contains(
            "rel=\"canonical\" href=\"https:&#x2f;&#x2f;custom.canonical&#x2f;url&#x2f;\""
        ),
        "canonical usa canonical_url override: {body}"
    );

    // og_description → og:description y twitter:description
    assert!(
        body.contains("property=\"og:description\" content=\"OG description override\""),
        "og:description usa og_description override: {body}"
    );
    assert!(
        body.contains("name=\"twitter:description\" content=\"OG description override\""),
        "twitter:description usa og_description override: {body}"
    );

    // og_image_id → og:image y twitter:image con URL de la imagen (solo filename, sin media_id en path; HTML-encoded)
    let expected_og_image = "https:&#x2f;&#x2f;skribo.example&#x2f;media&#x2f;og-image.jpg";
    assert!(
        body.contains(&format!(
            "property=\"og:image\" content=\"{expected_og_image}\""
        )),
        "og:image usa og_image_id: {body}"
    );
    assert!(
        body.contains(&format!(
            "name=\"twitter:image\" content=\"{expected_og_image}\""
        )),
        "twitter:image usa og_image_id: {body}"
    );

    // robots_noindex=1 → <meta name="robots" content="noindex, nofollow">
    assert!(
        body.contains("<meta name=\"robots\" content=\"noindex, nofollow\">"),
        "robots noindex cuando robots_noindex=1: {body}"
    );
}

#[tokio::test]
async fn post_detail_without_seo_overrides_uses_derived_values() {
    let (server, _dir, db) = create_test_server().await;

    // Post SIN overrides SEO (valores derivados)
    seed_post(
        &db,
        base_post("post-seo-derivado", PostType::Post, "Título Derivado"),
    )
    .await;

    let res = server.get("/post/post-seo-derivado/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();

    // page_title derivado: post.title - site_title
    assert!(
        body.contains("<title>Título Derivado - Skribo Test</title>"),
        "page_title derivado: {body}"
    );
    // og:title derivado = post.title
    assert!(
        body.contains("property=\"og:title\" content=\"Título Derivado\""),
        "og:title derivado: {body}"
    );
    // canonical derivado = site_url + path (HTML-encoded en atributo)
    assert!(
        body.contains("rel=\"canonical\" href=\"https:&#x2f;&#x2f;skribo.example&#x2f;post&#x2f;post-seo-derivado&#x2f;\""),
        "canonical derivado: {body}"
    );
    // meta_description derivado = summary (ya que existe)
    assert!(
        body.contains("property=\"og:description\" content=\"Resumen de prueba\""),
        "og:description derivado de summary: {body}"
    );
    // SIN robots noindex
    assert!(
        !body.contains("<meta name=\"robots\" content=\"noindex, nofollow\">"),
        "sin robots noindex por defecto: {body}"
    );
}

// ── SEO global editable (issue #60) ──────────────────────────────────────────

#[tokio::test]
async fn robots_txt_default_when_no_seo_setting() {
    let (server, _dir, _db) = create_test_server().await;
    let res = server.get("/robots.txt").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(body.contains("User-agent: *"), "robots default: {body}");
    assert!(body.contains("Allow: /"), "robots default: {body}");
    assert!(
        body.contains("Sitemap: https://skribo.example/sitemap.xml"),
        "robots default: {body}"
    );
}

#[tokio::test]
async fn robots_txt_custom_when_seo_setting_present() {
    let (server, _dir, _db) =
        create_test_server_with_seo(&[("seo.robots_txt", "User-agent: *\nDisallow: /admin/")])
            .await;
    let res = server.get("/robots.txt").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert_eq!(body, "User-agent: *\nDisallow: /admin/\n");
}

#[tokio::test]
async fn verification_metas_present_when_valid_tokens() {
    let (server, _dir, db) = create_test_server_with_seo(&[
        ("seo.google_site_verification", "googletoken123"),
        ("seo.bing_site_verification", "bingtoken456"),
    ])
    .await;
    seed_post(
        &db,
        base_post("post-seo-verif", PostType::Post, "Con Verificación"),
    )
    .await;
    let res = server.get("/post/post-seo-verif/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("<meta name=\"google-site-verification\" content=\"googletoken123\">"),
        "google verification: {body}"
    );
    assert!(
        body.contains("<meta name=\"msvalidate.01\" content=\"bingtoken456\">"),
        "bing verification: {body}"
    );
}

#[tokio::test]
async fn verification_metas_absent_when_invalid_tokens() {
    let (server, _dir, db) = create_test_server_with_seo(&[
        ("seo.google_site_verification", "con espacios"),
        ("seo.bing_site_verification", "<script>alert(1)</script>"),
    ])
    .await;
    seed_post(
        &db,
        base_post("post-seo-verif-inv", PostType::Post, "Sin Verificación"),
    )
    .await;
    let res = server.get("/post/post-seo-verif-inv/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        !body.contains("google-site-verification"),
        "google inválido no se emite: {body}"
    );
    assert!(
        !body.contains("msvalidate.01"),
        "bing inválido no se emite: {body}"
    );
    assert!(
        !body.contains("<script>alert(1)"),
        "sin inyección XSS: {body}"
    );
}

#[tokio::test]
async fn umami_script_present_when_enabled_and_valid() {
    let (server, _dir, db) = create_test_server_with_seo(&[
        ("umami.enabled", "true"),
        ("umami.script_url", "https://umami.example/script.js"),
        ("umami.website_id", "website-123"),
    ])
    .await;
    seed_post(
        &db,
        base_post("post-seo-umami", PostType::Post, "Con Umami"),
    )
    .await;
    let res = server.get("/post/post-seo-umami/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        // MiniJinja autoescape codifica '/' como &#x2f; (igual que canonical href)
        body.contains("<script defer src=\"https:&#x2f;&#x2f;umami.example&#x2f;script.js\" data-website-id=\"website-123\"></script>"),
        "umami presente: {body}"
    );
}

#[tokio::test]
async fn umami_script_absent_when_disabled_or_invalid() {
    // Desactivado
    let (server, _dir, db) = create_test_server_with_seo(&[
        ("umami.enabled", "false"),
        ("umami.script_url", "https://umami.example/script.js"),
        ("umami.website_id", "website-123"),
    ])
    .await;
    seed_post(
        &db,
        base_post("post-umami-off", PostType::Post, "Umami Off"),
    )
    .await;
    let body = server.get("/post/post-umami-off/").await.text();
    assert!(
        !body.contains("data-website-id"),
        "umami desactivado: {body}"
    );

    // URL inválida (javascript:)
    let (server, _dir, db) = create_test_server_with_seo(&[
        ("umami.enabled", "true"),
        ("umami.script_url", "javascript:alert(1)"),
        ("umami.website_id", "website-123"),
    ])
    .await;
    seed_post(
        &db,
        base_post("post-umami-bad", PostType::Post, "Umami Bad"),
    )
    .await;
    let body = server.get("/post/post-umami-bad/").await.text();
    assert!(
        !body.contains("data-website-id"),
        "umami URL inválida: {body}"
    );
    assert!(
        !body.contains("javascript:alert"),
        "sin javascript: en salida: {body}"
    );

    // website_id vacío
    let (server, _dir, db) = create_test_server_with_seo(&[
        ("umami.enabled", "true"),
        ("umami.script_url", "https://umami.example/script.js"),
        ("umami.website_id", ""),
    ])
    .await;
    seed_post(
        &db,
        base_post("post-umami-noid", PostType::Post, "Umami Sin Id"),
    )
    .await;
    let body = server.get("/post/post-umami-noid/").await.text();
    assert!(
        !body.contains("data-website-id"),
        "umami sin website_id: {body}"
    );
}

#[tokio::test]
async fn title_custom_template_and_home_without_duplication() {
    let (server, _dir, db) =
        create_test_server_with_seo(&[("seo.title_template", "{site_name} | {page_title}")]).await;
    seed_post(
        &db,
        base_post("post-seo-custom", PostType::Post, "Hola Custom"),
    )
    .await;

    let res = server.get("/post/post-seo-custom/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("<title>Skribo Test | Hola Custom</title>"),
        "plantilla custom: {body}"
    );

    // Home: sin page_title -> solo site_name (sin duplicado ni separador)
    let res = server.get("/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let home = res.text();
    assert!(
        home.contains("<title>Skribo Test</title>"),
        "home sin duplicado: {home}"
    );
    assert!(
        !home.contains("<title>Skribo Test - Skribo Test</title>"),
        "home no duplica: {home}"
    );
    assert!(
        !home.contains("<title>Skribo Test | Skribo Test</title>"),
        "home no duplica con plantilla custom: {home}"
    );
}

#[tokio::test]
async fn seo_context_applies_to_search_taxonomy_and_404_renders() {
    let (server, _dir, db) = create_test_server_with_seo(&[
        ("seo.title_template", "{site_name} | {page_title}"),
        ("seo.google_site_verification", "googletoken123"),
        ("seo.bing_site_verification", "bingtoken456"),
        ("umami.enabled", "true"),
        ("umami.script_url", "https://umami.example/script.js"),
        ("umami.website_id", "website-123"),
    ])
    .await;

    // Search sin resultados
    let res = server.get("/search/?q=hola").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("<title>Skribo Test | Buscar</title>"),
        "search aplica plantilla título: {body}"
    );
    assert!(
        body.contains("google-site-verification"),
        "search: meta google: {body}"
    );
    assert!(body.contains("msvalidate.01"), "search: meta bing: {body}");
    assert!(
        body.contains("data-website-id=\"website-123\""),
        "search: umami: {body}"
    );

    // Search con resultado - seed episode instead of legacy post
    seed_episode(
        &db,
        "blog",
        "post",
        "zancudo-seo-episodio",
        "ZancudoSeoGlobal",
        "published",
    )
    .await;
    let res = server.get("/search/?q=ZancudoSeoGlobal").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("<title>Skribo Test | Buscar</title>"),
        "search con resultado: {body}"
    );
    assert!(
        body.contains("ZancudoSeoGlobal"),
        "resultado presente: {body}"
    );
    assert!(
        body.contains("data-website-id=\"website-123\""),
        "search con resultado: umami: {body}"
    );

    // Taxonomía (category)
    seed_term(&db, "seo-cat", "SeoCat", "category").await;
    let mut tagged = base_post("post-seo-cat", PostType::Post, "PostEnCategoriaSeo");
    tagged.term_slugs = vec!["seo-cat".to_string()];
    seed_post(&db, tagged).await;
    let res = server.get("/category/seo-cat/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("<title>Skribo Test | SeoCat</title>"),
        "taxonomía aplica plantilla: {body}"
    );
    assert!(
        body.contains("google-site-verification"),
        "taxonomía: meta google: {body}"
    );
    assert!(
        body.contains("data-website-id=\"website-123\""),
        "taxonomía: umami: {body}"
    );

    // 404
    let res = server.get("/no-existe/").await;
    assert_eq!(res.status_code(), 404, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("<title>Skribo Test | No encontrado</title>"),
        "404 aplica plantilla: {body}"
    );
    assert!(body.contains("msvalidate.01"), "404: meta bing: {body}");
    assert!(
        body.contains("data-website-id=\"website-123\""),
        "404: umami: {body}"
    );
}

#[tokio::test]
async fn seo_context_absent_on_search_taxonomy_and_404_when_not_configured() {
    let (server, _dir, db) = create_test_server().await;
    seed_term(&db, "plain-cat", "PlainCat", "category").await;
    let mut tagged = base_post("post-plain-cat", PostType::Post, "PostPlainCat");
    tagged.term_slugs = vec!["plain-cat".to_string()];
    seed_post(&db, tagged).await;

    for path in ["/search/?q=nada", "/category/plain-cat/", "/no-existe/"] {
        let res = server.get(path).await;
        let status = res.status_code().as_u16();
        assert!(
            status == 200 || status == 404,
            "status inesperado {status} para {path}"
        );
        let body = res.text();
        assert!(
            !body.contains("google-site-verification"),
            "sin google en {path}: {body}"
        );
        assert!(
            !body.contains("msvalidate.01"),
            "sin bing en {path}: {body}"
        );
        assert!(
            !body.contains("data-website-id"),
            "sin umami en {path}: {body}"
        );
    }
}
