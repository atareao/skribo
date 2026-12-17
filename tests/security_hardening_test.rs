//! Tests de endurecimiento de seguridad pública post-auditoría:
//! - JSON-LD HTML-safe (sin ruptura de `</script>`).
//! - canonical/og:url sin inyección (encoding + sin `|safe`), 404 sin reflejar path.
//! - Validación/normalización de slug (400 si inválido).
//! - Redirects same-site sin open redirect ni self-loop.
//! - Huecos: home vacía, visibility=password (sitemap delete/update: ignorados aquí por migración Fase 3.2; cobertura activa en tests/sitemap_feeds_test.rs).

use axum::http::StatusCode;
use axum_test::TestServer;
use serde_json::json;
use skribo::config::AppConfig;
use skribo::content::db::create_post;
use skribo::content::models::{NewPost, PostStatus, PostType, Visibility};
use skribo::db::Database;
use skribo::web::create_router;
use std::sync::Arc;
use tempfile::TempDir;

const SESSION_SECRET: &str = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

async fn create_test_server() -> (
    TestServer,
    Arc<TempDir>,
    Database,
    skribo::config::settings::SettingsStore,
) {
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
            ("auth.session_secret", SESSION_SECRET, true, "auth", None),
            ("auth.admin_email", "admin@example.com", false, "auth", None),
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
    settings.reload().await.unwrap();

    let router = create_router(db.clone(), config, settings.clone())
        .await
        .unwrap();
    let server = TestServer::new(router);
    (server, dir, db, settings)
}

async fn auth_cookie(server: &mut TestServer) {
    let value =
        skribo::api::auth::session_cookie_value("admin@example.com", SESSION_SECRET).unwrap();
    server.add_cookie(cookie::Cookie::new("skribo_session", value));
}

fn base_post(slug: &str, title: &str) -> NewPost {
    NewPost {
        featured_media_id: None,
        external_id: None,
        slug: slug.to_string(),
        post_type: PostType::Post,
        title: title.to_string(),
        summary: Some("Resumen de prueba".to_string()),
        content_md: "# Contenido\n\nTexto.".to_string(),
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

/// Extrae el bloque JSON-LD crudo (sin parsear) del HTML.
fn extract_json_ld_raw(html: &str) -> &str {
    let start = html
        .find("<script type=\"application/ld+json\">")
        .expect("debe existir bloque JSON-LD");
    let rest = &html[start + "<script type=\"application/ld+json\">".len()..];
    let end = rest.find("</script>").expect("JSON-LD sin cierre");
    &rest[..end]
}

async fn insert_redirect(db: &Database, from: &str, to: &str, status: i64) {
    let id = uuid::Uuid::now_v7().to_string();
    sqlx::query("INSERT INTO redirects (id, from_path, to_path, status_code) VALUES (?, ?, ?, ?)")
        .bind(id)
        .bind(from)
        .bind(to)
        .bind(status)
        .execute(&db.write_pool)
        .await
        .unwrap();
}

async fn insert_post_sql(db: &Database, slug: &str, title: &str, summary: &str, visibility: &str) {
    let id = uuid::Uuid::now_v7().to_string();
    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at, created_at, updated_at, chapter_order) \
         VALUES (?, ?, 'post', ?, ?, '# x', '<p>x</p>', 'published', ?, ?, ?, ?, 0)",
    )
    .bind(&id)
    .bind(slug)
    .bind(title)
    .bind(summary)
    .bind(visibility)
    .bind(&now)
    .bind(&now)
    .bind(&now)
    .execute(&db.write_pool)
    .await
    .unwrap();
}

fn payload(slug: &str) -> serde_json::Value {
    json!({
        "slug": slug,
        "post_type": "post",
        "title": "Hola mundo",
        "summary": "Resumen",
        "content_md": "# Hola",
        "status": "draft",
        "visibility": "public"
    })
}

// ── 1) CRÍTICO: XSS por ruptura de <script> en JSON-LD ──────────────────────

#[tokio::test]
async fn json_ld_summary_with_script_breakout_is_html_escaped() {
    let (server, _dir, db, _settings) = create_test_server().await;
    let evil = "</script><script>alert(1)</script>";
    let mut input = base_post("post-malicioso", "Titulo normal");
    input.summary = Some(evil.to_string());
    seed(&db, input).await;

    let res = server.get("/post/post-malicioso/").await;
    assert_eq!(res.status_code(), StatusCode::OK, "body: {}", res.text());
    let body = res.text();

    // Ninguna secuencia ejecutable literal en todo el documento.
    assert!(
        !body.contains("</script><script>alert(1)</script>"),
        "el payload no debe aparecer literal ejecutable: {body}"
    );

    // El bloque JSON-LD sigue siendo JSON válido y conserva el valor original.
    let raw = extract_json_ld_raw(&body);
    assert!(
        !raw.contains("</script>"),
        "el JSON-LD no debe contener </script> literal (rompe el contexto): {raw}"
    );
    assert!(
        raw.contains("\\u003c"),
        "debe escapar < como \\u003c para HTML-script: {raw}"
    );
    let parsed: serde_json::Value =
        serde_json::from_str(raw).expect("JSON-LD debe seguir siendo JSON válido");
    assert_eq!(
        parsed["description"].as_str(),
        Some(evil),
        "el valor round-trip debe ser el original: {parsed}"
    );
}

#[tokio::test]
async fn json_ld_title_with_script_breakout_is_html_escaped() {
    let (server, _dir, db, _settings) = create_test_server().await;
    let evil = "x</script><script>alert(2)</script>";
    seed(&db, base_post("post-titulo-malicioso", evil)).await;

    let res = server.get("/post/post-titulo-malicioso/").await;
    assert_eq!(res.status_code(), StatusCode::OK, "body: {}", res.text());
    let body = res.text();
    let raw = extract_json_ld_raw(&body);
    assert!(
        !raw.contains("</script>"),
        "el JSON-LD no debe contener </script> literal: {raw}"
    );
    let parsed: serde_json::Value =
        serde_json::from_str(raw).expect("JSON-LD debe seguir siendo JSON válido");
    assert_eq!(parsed["headline"].as_str(), Some(evil), "JSON-LD: {parsed}");
}

// ── 2) ALTO: canonical/og:url sin inyección + slug validado ─────────────────

#[tokio::test]
async fn canonical_percent_encodes_quote_in_slug_path() {
    let (server, _dir, db, _settings) = create_test_server().await;
    // Slug hostil insertado por debajo de la validación (defensa en profundidad
    // en la construcción de URL/canonical, no solo en el CRUD).
    insert_post_sql(&db, "a\"b", "Titulo raro", "Resumen", "public").await;

    let res = server.get("/post/a%22b/").await;
    assert_eq!(res.status_code(), StatusCode::OK, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("a%22b") && body.contains("canonical"),
        "canonical debe llevar el slug percent-encoded: {body}"
    );
    assert!(
        !body.contains("post/a\"b"),
        "el slug con comilla no debe aparecer crudo: {body}"
    );
}

#[tokio::test]
async fn not_found_does_not_reflect_request_path_in_canonical() {
    let (server, _dir, _db, _settings) = create_test_server().await;

    let res = server
        .get("/post/%22%3E%3Cscript%3Ealert(1)%3C/script%3E/")
        .await;
    assert_eq!(
        res.status_code(),
        StatusCode::NOT_FOUND,
        "body: {}",
        res.text()
    );
    let body = res.text();
    assert!(
        body.contains("rel=\"canonical\"")
            && body.contains("skribo.example")
            && !body.contains("alert(1)")
            && !body.contains("%22%3E%3Cscript"),
        "el 404 debe usar la home como canonical, sin reflejar el path: {body}"
    );
    // Además no debe contener el path malicioso en ningún atributo.
    assert!(
        !body.contains("/post/%22"),
        "no debe reflejar el path de la request: {body}"
    );
    assert!(
        !body.contains("%22"),
        "no debe reflejarse el path codificado de la request: {body}"
    );
    assert!(
        !body.contains("<script>alert(1)</script>"),
        "no debe reflejarse HTML malicioso: {body}"
    );
}

#[tokio::test]
async fn invalid_slug_rejected_with_400_via_api() {
    let (mut server, _dir, _db, _settings) = create_test_server().await;
    auth_cookie(&mut server).await;

    for slug in [
        "../etc",
        "mayus!",
        "con espacio",
        "-empieza-guion",
        "doble--guion",
        "",
    ] {
        let res = server.post("/api/admin/posts").json(&payload(slug)).await;
        assert_eq!(
            res.status_code(),
            StatusCode::BAD_REQUEST,
            "slug {slug:?} debe dar 400, body: {}",
            res.text()
        );
    }
}

#[tokio::test]
async fn slug_normalized_trim_and_lowercase_via_api() {
    let (mut server, _dir, _db, _settings) = create_test_server().await;
    auth_cookie(&mut server).await;

    let res = server
        .post("/api/admin/posts")
        .json(&payload("  Hola-Mundo  "))
        .await;
    assert_eq!(res.status_code(), 201, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["slug"], "hola-mundo", "slug normalizado: {body}");
}

#[tokio::test]
async fn invalid_slug_rejected_at_db_layer() {
    let (_server, _dir, db, _settings) = create_test_server().await;
    let err = create_post(&db.write_pool, &base_post("../etc-passwd", "Titulo")).await;
    assert!(
        err.is_err(),
        "create_post debe rechazar slug con path traversal"
    );
}

// ── 3) ALTO: open redirect / bucle en redirects ─────────────────────────────

#[tokio::test]
async fn open_redirect_external_and_protocol_relative_return_404() {
    let (server, _dir, db, _settings) = create_test_server().await;
    insert_redirect(&db, "/evil-ext/", "https://evil.com/phish", 301).await;
    insert_redirect(&db, "/evil-proto/", "//evil.com/phish", 301).await;

    for path in ["/evil-ext/", "/evil-proto/"] {
        let res = server.get(path).await;
        assert_eq!(
            res.status_code(),
            StatusCode::NOT_FOUND,
            "{path} no debe redirigir a destino externo, body: {}",
            res.text()
        );
        let loc = res
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        assert!(
            !loc.contains("evil.com"),
            "{path} no debe emitir Location externa: {loc}"
        );
    }
}

#[tokio::test]
async fn encoded_separator_redirects_return_404() {
    let (server, _dir, db, _settings) = create_test_server().await;
    // Separadores (%2f=/, %5c=\) percent-encoded en posición de autoridad:
    // al decodificarlos equivalen a `//evil.com` o `/\evil.com`
    // (protocol-relative / truco con backslash). No deben redirigir.
    let casos = [
        ("/evil-enc-1/", "/%2f%2fevil.com/phish"),
        ("/evil-enc-2/", "/%2fevil.com/phish"),
        ("/evil-enc-3/", "/%5c%5cevil.com/phish"),
        ("/evil-enc-4/", "/%5cevil.com/phish"),
        ("/evil-enc-5/", "%2f%2fevil.com/phish"),
        ("/evil-enc-6/", "%5cevil.com/phish"),
        ("/evil-enc-7/", "/%2F%2Fevil.com/phish"),
        ("/evil-enc-8/", "/%2f\\evil.com/phish"),
        ("/evil-enc-9/", "/%252f%252fevil.com/phish"),
    ];
    for (from, to) in casos {
        insert_redirect(&db, from, to, 301).await;
    }

    for (from, _to) in casos {
        let res = server.get(from).await;
        assert_eq!(
            res.status_code(),
            StatusCode::NOT_FOUND,
            "{from} con separador encoded no debe redirigir, body: {}",
            res.text()
        );
        let loc = res
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .unwrap_or_default()
            .to_string();
        assert!(
            !loc.contains("evil.com"),
            "{from} no debe emitir Location externa: {loc}"
        );
    }

    // Legítimo same-site con encoded en el cuerpo (no en la autoridad) sigue.
    insert_redirect(&db, "/vieja-enc-ok/", "/ruta%20con-espacio/", 302).await;
    let res = server.get("/vieja-enc-ok/").await;
    assert_eq!(
        res.status_code(),
        StatusCode::FOUND,
        "redirect legítimo same-site debe conservar su status, body: {}",
        res.text()
    );
}

#[tokio::test]
async fn self_loop_redirect_returns_404() {
    let (server, _dir, db, _settings) = create_test_server().await;
    insert_redirect(&db, "/auto-bucle/", "/auto-bucle/", 301).await;

    let res = server.get("/auto-bucle/").await;
    assert_eq!(
        res.status_code(),
        StatusCode::NOT_FOUND,
        "self-loop no debe redirigir: {}",
        res.text()
    );
}

#[tokio::test]
async fn valid_same_site_redirect_still_works_with_saved_status() {
    let (server, _dir, db, _settings) = create_test_server().await;
    insert_redirect(&db, "/vieja/", "/destino/", 301).await;

    let res = server.get("/vieja/").await;
    assert_eq!(
        res.status_code(),
        StatusCode::MOVED_PERMANENTLY,
        "body: {}",
        res.text()
    );
    let loc = res
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string();
    assert_eq!(loc, "/destino/");
}

// ── 4) Huecos: home vacía, visibility=password (sitemap delete/update ignorados por migración Fase 3.2) ──

async fn sitemap_child_body(server: &TestServer) -> String {
    let index = server.get("/sitemap.xml").await;
    assert_eq!(
        index.status_code(),
        StatusCode::OK,
        "body: {}",
        index.text()
    );
    let index_body = index.text();
    let start = index_body.find("<loc>").expect("index con locs");
    let rest = &index_body[start + 5..];
    let end = rest.find("</loc>").expect("loc cerrado");
    let loc = &rest[..end];
    let path = loc.strip_prefix("https://skribo.example").unwrap_or(loc);
    let child = server.get(path).await;
    assert_eq!(
        child.status_code(),
        StatusCode::OK,
        "body: {}",
        child.text()
    );
    child.text()
}

#[ignore = "premisa legacy: siembra la API admin de posts y asume caché RAM del sitemap, retirada en Fase 3.2 (generación bajo demanda); cobertura equivalente del modelo nuevo en tests/sitemap_feeds_test.rs"]
#[tokio::test]
async fn sitemap_reflects_delete_via_api() {
    let (mut server, _dir, _db, _settings) = create_test_server().await;
    auth_cookie(&mut server).await;

    let mut p = payload("borrable");
    p["status"] = json!("published");
    let created = server.post("/api/admin/posts").json(&p).await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());
    let id = created.json::<serde_json::Value>()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let before = sitemap_child_body(&server).await;
    assert!(
        before.contains("https://skribo.example/post/borrable/"),
        "sitemap inicial incluye el post: {before}"
    );

    let del = server.delete(&format!("/api/admin/posts/{id}")).await;
    assert_eq!(del.status_code(), StatusCode::OK, "body: {}", del.text());

    let after = sitemap_child_body(&server).await;
    assert!(
        !after.contains("borrable"),
        "tras borrar (invalidación), el sitemap ya no incluye el post: {after}"
    );
}

#[ignore = "premisa legacy: siembra la API admin de posts y asume caché RAM del sitemap, retirada en Fase 3.2 (generación bajo demanda); cobertura equivalente del modelo nuevo en tests/sitemap_feeds_test.rs"]
#[tokio::test]
async fn sitemap_reflects_slug_update_via_api() {
    let (mut server, _dir, _db, _settings) = create_test_server().await;
    auth_cookie(&mut server).await;

    let mut p = payload("slug-viejo");
    p["status"] = json!("published");
    let created = server.post("/api/admin/posts").json(&p).await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());
    let id = created.json::<serde_json::Value>()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let before = sitemap_child_body(&server).await;
    assert!(before.contains("slug-viejo"), "inicial: {before}");

    let mut upd = payload("slug-nuevo");
    upd["status"] = json!("published");
    let put = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&upd)
        .await;
    assert_eq!(put.status_code(), 200, "body: {}", put.text());

    let after = sitemap_child_body(&server).await;
    assert!(
        after.contains("https://skribo.example/post/slug-nuevo/"),
        "tras actualizar, el sitemap refleja el slug nuevo: {after}"
    );
    assert!(
        !after.contains("slug-viejo"),
        "tras actualizar, el slug viejo ya no aparece: {after}"
    );
}

#[tokio::test]
async fn home_with_zero_posts_renders_200() {
    let (server, _dir, _db, _settings) = create_test_server().await;
    let res = server.get("/").await;
    assert_eq!(res.status_code(), StatusCode::OK, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("Skribo Test"),
        "home vacía renderiza la plantilla con el título del sitio: {body}"
    );
}

#[tokio::test]
async fn password_visibility_detail_returns_404() {
    let (server, _dir, db, _settings) = create_test_server().await;
    let mut input = base_post("protegido", "Secreto");
    input.visibility = Visibility::Password;
    input.password_hash = Some("hash".to_string());
    seed(&db, input).await;

    let res = server.get("/post/protegido/").await;
    assert_eq!(
        res.status_code(),
        StatusCode::NOT_FOUND,
        "visibility=password no es público: {}",
        res.text()
    );
}

#[tokio::test]
async fn feed_neutralizes_xml_control_characters() {
    let (server, _dir, db, _settings) = create_test_server().await;
    insert_post_sql(
        &db,
        "post-control",
        "Titulo\u{0001}malo",
        "Resumen\u{0002}malo",
        "public",
    )
    .await;

    let res = server.get("/feed.xml").await;
    assert_eq!(res.status_code(), StatusCode::OK, "body: {}", res.text());
    let body = res.text();
    assert!(
        !body.contains('\u{0001}') && !body.contains('\u{0002}'),
        "los caracteres de control inválidos en XML 1.0 deben neutralizarse: {body:?}"
    );
}
