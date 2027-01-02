//! Admin API tests for Series, Episodios, Páginas, Comentarios, Redirecciones y Configuración.
//! Estos tests están en fase RED: las rutas aún no existen, por lo que todos fallarán
//! con 404/405 esperado. Cumplen el spec admin-api-ui-series-episodes.

use axum_test::TestServer;
use serde_json::json;
use skribo::web::create_router;
use std::sync::Arc;
use tempfile::TempDir;

const SESSION_SECRET: &str = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

async fn create_test_server() -> (
    TestServer,
    Arc<TempDir>,
    skribo::db::Database,
    skribo::config::settings::SettingsStore,
) {
    let dir = Arc::new(TempDir::new().unwrap());
    let db_path = dir.path().join("test.db");
    let config = skribo::config::AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_path: db_path.clone(),
        media_dir: dir.path().join("media"),
        log_level: "info".to_string(),
        log_format: "json".to_string(),
        trust_proxy: false,
    };
    std::fs::create_dir_all(&config.media_dir).unwrap();

    let db = skribo::db::Database::new(&db_path).await.unwrap();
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

fn auth_cookie(server: &mut TestServer, _settings: &skribo::config::settings::SettingsStore) {
    let value =
        skribo::api::auth::session_cookie_value("admin@example.com", SESSION_SECRET).unwrap();
    server.add_cookie(cookie::Cookie::new("skribo_session", value));
}

// -------------------------------------------------------
// Auth: petición sin sesión → 401/403
// -------------------------------------------------------

#[tokio::test]
async fn admin_api_auth_no_session_401() {
    let (server, _dir, _db, _settings) = create_test_server().await;
    // No auth cookie - petición directa

    // GET /api/admin/series
    let res = server.get("/api/admin/series").await;
    assert_eq!(
        res.status_code(),
        401,
        "series list sin auth: {}",
        res.text()
    );

    // POST /api/admin/series
    let res = server.post("/api/admin/series").json(&json!({})).await;
    assert_eq!(
        res.status_code(),
        401,
        "series create sin auth: {}",
        res.text()
    );

    // GET /api/admin/pages
    let res = server.get("/api/admin/pages").await;
    assert_eq!(
        res.status_code(),
        401,
        "pages list sin auth: {}",
        res.text()
    );

    // GET /api/admin/redirects
    let res = server.get("/api/admin/redirects").await;
    assert_eq!(
        res.status_code(),
        401,
        "redirects list sin auth: {}",
        res.text()
    );

    // GET /api/admin/comments
    let res = server.get("/api/admin/comments").await;
    assert_eq!(
        res.status_code(),
        401,
        "comments list sin auth: {}",
        res.text()
    );

    // GET /api/admin/settings
    let res = server.get("/api/admin/settings").await;
    assert_eq!(res.status_code(), 401, "settings sin auth: {}", res.text());
}

// -------------------------------------------------------
// Series: CRUD + reorder; slug reservado rechazado
// -------------------------------------------------------

/// Serie: creación con slug válido (spec: 201 + slug único)
#[tokio::test]
async fn admin_api_series_create_valid_slug() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res = server
        .post("/api/admin/series")
        .json(&json!({
            "slug": "blog-test",
            "title": "Blog",
            "type": "post"
        }))
        .await;
    assert_eq!(res.status_code(), 201, "create series: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["slug"], "blog-test");
    assert_eq!(body["title"], "Blog");
    assert!(body["id"].is_number() || body["id"].is_string());
}

/// Serie: listado paginado con filtros
#[tokio::test]
async fn admin_api_series_list() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res = server.get("/api/admin/series?limit=10&offset=0").await;
    assert_eq!(res.status_code(), 200, "list series: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["items"].is_array());
    assert!(body["total"].is_number() || body["total"].is_i64());
}

/// #117: paginación real en backend — limit/offset aplicados y total real.
#[tokio::test]
async fn admin_api_series_list_pagination() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // La migración siembra series de demo: limpiar para partir de cero.
    sqlx::query("DELETE FROM episodes")
        .execute(&db.write_pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM series")
        .execute(&db.write_pool)
        .await
        .unwrap();

    // 12 posts + 3 podcasts = 15 series.
    for i in 0..12 {
        let res = server
            .post("/api/admin/series")
            .json(&json!({
                "slug": format!("pg-post-{i}"),
                "title": format!("Post {i}"),
                "type": "post",
            }))
            .await;
        assert_eq!(res.status_code(), 201, "create pg-post-{i}: {}", res.text());
    }
    for i in 0..3 {
        let res = server
            .post("/api/admin/series")
            .json(&json!({
                "slug": format!("pg-podcast-{i}"),
                "title": format!("Podcast {i}"),
                "type": "podcast",
            }))
            .await;
        assert_eq!(
            res.status_code(),
            201,
            "create pg-podcast-{i}: {}",
            res.text()
        );
    }

    // Página 1: limit=10 → 10 items, total 15.
    let res = server.get("/api/admin/series?limit=10&offset=0").await;
    assert_eq!(res.status_code(), 200, "list p1: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(
        body["items"].as_array().unwrap().len(),
        10,
        "página 1: 10 items"
    );
    assert_eq!(body["total"], 15, "total real = 15");

    // Página 2: offset=10 → 5 items, total 15.
    let res = server.get("/api/admin/series?limit=10&offset=10").await;
    assert_eq!(res.status_code(), 200, "list p2: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(
        body["items"].as_array().unwrap().len(),
        5,
        "página 2: 5 items"
    );
    assert_eq!(body["total"], 15);

    // Filtro por tipo: total y items solo del tipo filtrado.
    let res = server
        .get("/api/admin/series?type=podcast&limit=5&offset=0")
        .await;
    assert_eq!(res.status_code(), 200, "list podcast: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["items"].as_array().unwrap().len(), 3);
    assert_eq!(body["total"], 3, "total con type=podcast = 3");
    assert!(body["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|s| s["type"] == "podcast"));
}

/// #117: filtro por estado devuelve solo las series de ese estado.
#[tokio::test]
async fn admin_api_series_list_status_filter() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // La migración siembra series de demo: limpiar para partir de cero.
    sqlx::query("DELETE FROM episodes")
        .execute(&db.write_pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM series")
        .execute(&db.write_pool)
        .await
        .unwrap();

    // Una serie publicada y una borrador.
    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug":"st-pub","title":"Pub","type":"post","status":"published"}))
        .await;
    assert_eq!(res.status_code(), 201, "create published: {}", res.text());
    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug":"st-draft","title":"Draft","type":"post"}))
        .await;
    assert_eq!(res.status_code(), 201, "create draft: {}", res.text());

    let res = server.get("/api/admin/series?status=published").await;
    assert_eq!(res.status_code(), 200, "list published: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 1, "solo 1 serie publicada");
    let items = body["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["slug"], "st-pub");
    assert_eq!(items[0]["status"], "published");
}

/// series-list-view: filtro por título (`q`) en el listado de series.
#[tokio::test]
async fn admin_api_series_list_title_filter() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Partir de cero (la migración siembra series de demo).
    sqlx::query("DELETE FROM episodes")
        .execute(&db.write_pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM series")
        .execute(&db.write_pool)
        .await
        .unwrap();

    for (slug, title) in [
        ("tf-alpha", "Alpha"),
        ("tf-alphabeta", "Alpha Beta"),
        ("tf-gamma", "Gamma"),
    ] {
        let res = server
            .post("/api/admin/series")
            .json(&json!({"slug": slug, "title": title, "type": "post"}))
            .await;
        assert_eq!(res.status_code(), 201, "create {slug}: {}", res.text());
    }

    // Parcial + case-insensitive: q=ALPHA → Alpha y Alpha Beta.
    let res = server.get("/api/admin/series?q=ALPHA").await;
    assert_eq!(res.status_code(), 200, "list q: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 2, "q=ALPHA → 2 coincidencias");
    let mut slugs: Vec<&str> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["slug"].as_str().unwrap())
        .collect();
    slugs.sort();
    assert_eq!(slugs, vec!["tf-alpha", "tf-alphabeta"]);

    // q vacío → sin filtro de título (las 3).
    let res = server.get("/api/admin/series?q=").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 3, "q vacío → todas");

    // q se combina (AND) con type: todas son post → podcast da 0.
    let res = server.get("/api/admin/series?q=alpha&type=podcast").await;
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 0, "q + type=podcast → 0");
}

/// series-list-view: episodes_count y last_episode_at en el listado.
#[tokio::test]
async fn admin_api_series_list_episode_stats() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    sqlx::query("DELETE FROM episodes")
        .execute(&db.write_pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM series")
        .execute(&db.write_pool)
        .await
        .unwrap();

    // Serie con 2 episodios de fechas conocidas.
    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug":"st-con","title":"Con episodios","type":"podcast"}))
        .await;
    assert_eq!(res.status_code(), 201, "create con: {}", res.text());
    let series_id = res.json::<serde_json::Value>()["id"].as_i64().unwrap();

    // ep1 publicada el 2026-01-01; ep2 borrador creada el 2026-06-15.
    // last_episode_at debe ser MAX(COALESCE(published_at, created_at)) = 2026-06-15.
    sqlx::query(
        "INSERT INTO episodes (series_id, number, slug, title, status, published_at, created_at)
         VALUES (?, 1, 'ep-uno', 'Ep Uno', 'published', '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .bind(series_id)
    .execute(&db.write_pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO episodes (series_id, number, slug, title, status, published_at, created_at)
         VALUES (?, 2, 'ep-dos', 'Ep Dos', 'draft', NULL, '2026-06-15 00:00:00')",
    )
    .bind(series_id)
    .execute(&db.write_pool)
    .await
    .unwrap();

    // Serie sin episodios.
    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug":"st-sin","title":"Sin episodios","type":"post"}))
        .await;
    assert_eq!(res.status_code(), 201);

    let res = server.get("/api/admin/series?limit=100").await;
    assert_eq!(res.status_code(), 200, "list: {}", res.text());
    let body: serde_json::Value = res.json();
    let items = body["items"].as_array().unwrap();

    let con = items.iter().find(|s| s["slug"] == "st-con").unwrap();
    assert_eq!(con["episodes_count"], 2, "episodes_count = 2");
    assert_eq!(
        con["last_episode_at"].as_str().unwrap().get(..10),
        Some("2026-06-15"),
        "last_episode_at = MAX(COALESCE(published_at, created_at))"
    );

    let sin = items.iter().find(|s| s["slug"] == "st-sin").unwrap();
    assert_eq!(sin["episodes_count"], 0, "serie sin episodios → 0");
    assert!(
        sin["last_episode_at"].is_null(),
        "serie sin episodios → last_episode_at null"
    );
}

/// Serie: DELETE archiva (soft delete) conservando episodios (#125)
#[tokio::test]
async fn admin_api_series_delete_archives() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Partir de cero (la migración siembra series de demo).
    sqlx::query("DELETE FROM episodes")
        .execute(&db.write_pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM series")
        .execute(&db.write_pool)
        .await
        .unwrap();

    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug":"soft-del","title":"Soft Delete","type":"post"}))
        .await;
    assert_eq!(res.status_code(), 201, "create: {}", res.text());
    let created: serde_json::Value = res.json();
    let id = created["id"].as_i64().unwrap();

    // Dos episodios colgados de la serie.
    for n in 1..=2 {
        let res = server
            .post(&format!("/api/admin/series/{id}/episodes"))
            .json(&json!({"title":format!("Ep {n}"),"number":n,"content_md":"x"}))
            .await;
        assert_eq!(res.status_code(), 201, "create ep {n}: {}", res.text());
    }

    // DELETE → 200 con status archived (soft delete).
    let res = server.delete(&format!("/api/admin/series/{id}")).await;
    assert_eq!(res.status_code(), 200, "delete: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["ok"], true);
    assert_eq!(body["status"], "archived");

    // La fila sigue existiendo, archivada.
    let res = server.get(&format!("/api/admin/series/{id}")).await;
    assert_eq!(res.status_code(), 200, "get archived: {}", res.text());
    let got: serde_json::Value = res.json();
    assert_eq!(got["status"], "archived");
    assert_eq!(got["slug"], "soft-del");

    // Los episodios sobreviven.
    let res = server
        .get(&format!("/api/admin/series/{id}/episodes?limit=100"))
        .await;
    assert_eq!(res.status_code(), 200, "list eps: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 2, "los episodios sobreviven al archivado");

    // Idempotente: archivar de nuevo → 200.
    let res = server.delete(&format!("/api/admin/series/{id}")).await;
    assert_eq!(res.status_code(), 200, "re-delete: {}", res.text());

    // Inexistente → 404.
    let res = server.delete("/api/admin/series/999999").await;
    assert_eq!(res.status_code(), 404, "delete inexistente: {}", res.text());
}

/// Serie: GET by ID
#[tokio::test]
async fn admin_api_series_get_by_id() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // create first
    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-get","title":"Blog Get","type":"post"}))
        .await;
    assert_eq!(res.status_code(), 201, "create: {}", res.text());
    let created: serde_json::Value = res.json();
    let id = created["id"].as_i64().unwrap_or(0);
    assert!(id > 0);

    let res = server.get(&format!("/api/admin/series/{id}")).await;
    assert_eq!(res.status_code(), 200, "get series: {}", res.text());
    let got: serde_json::Value = res.json();
    assert_eq!(got["slug"], "blog-get");
}

/// Serie: GET by-slug — devuelve la serie completa por slug (spec
/// series-detail-redesign). La SPA accede al detalle por slug.
#[tokio::test]
async fn admin_api_series_get_by_slug() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res = server
        .post("/api/admin/series")
        .json(&json!({
            "slug": "serie-by-slug",
            "title": "Serie By Slug",
            "type": "show",
            "intro_content_md": "# Intro",
            "seo_title": "SEO Serie",
            "seo_description": "Descripción SEO"
        }))
        .await;
    assert_eq!(res.status_code(), 201, "create: {}", res.text());
    let created: serde_json::Value = res.json();
    let id = created["id"].as_i64().unwrap_or(0);
    assert!(id > 0);

    // by-slug devuelve la serie completa (misma forma que GET /{id})
    let res = server.get("/api/admin/series/by-slug/serie-by-slug").await;
    assert_eq!(res.status_code(), 200, "get by slug: {}", res.text());
    let got: serde_json::Value = res.json();
    assert_eq!(got["id"].as_i64().unwrap_or(0), id, "mismo id");
    assert_eq!(got["slug"], "serie-by-slug");
    assert_eq!(got["title"], "Serie By Slug");
    assert_eq!(got["type"], "show");
    assert_eq!(got["intro_content_md"], "# Intro");
    assert_eq!(got["seo_title"], "SEO Serie");
    assert_eq!(got["seo_description"], "Descripción SEO");

    // slug inexistente → 404
    let res = server.get("/api/admin/series/by-slug/no-existe").await;
    assert_eq!(res.status_code(), 404, "slug inexistente debe dar 404");
}

/// Serie: PUT update
#[tokio::test]
async fn admin_api_series_update() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-upd","title":"Blog","type":"post"}))
        .await;
    assert_eq!(res.status_code(), 201);
    let created: serde_json::Value = res.json();
    let id = created["id"].as_i64().unwrap();

    let res = server
        .put(&format!("/api/admin/series/{id}"))
        .json(&json!({"slug":"blog-upd","title":"Blog Updated","type":"post"}))
        .await;
    assert_eq!(res.status_code(), 200, "update series: {}", res.text());
    let updated: serde_json::Value = res.json();
    assert_eq!(updated["title"], "Blog Updated");
}

/// Serie: DELETE (soft delete / archive)
#[tokio::test]
async fn admin_api_series_delete() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-del","title":"Blog Del","type":"post"}))
        .await;
    assert_eq!(res.status_code(), 201);
    let created: serde_json::Value = res.json();
    let id = created["id"].as_i64().unwrap();

    let res = server.delete(&format!("/api/admin/series/{id}")).await;
    assert!(
        res.status_code() == 200 || res.status_code() == 204,
        "delete series: {}",
        res.text()
    );
}

/// Serie: reorder
#[tokio::test]
async fn admin_api_series_reorder() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let r1 = server
        .post("/api/admin/series")
        .json(&json!({"slug":"s1","title":"S1","type":"post"}))
        .await;
    assert_eq!(r1.status_code(), 201);
    let s1: serde_json::Value = r1.json();
    let id1 = s1["id"].as_i64().unwrap();
    let r2 = server
        .post("/api/admin/series")
        .json(&json!({"slug":"s2","title":"S2","type":"post"}))
        .await;
    assert_eq!(r2.status_code(), 201);
    let s2: serde_json::Value = r2.json();
    let id2 = s2["id"].as_i64().unwrap();

    let res = server
        .post("/api/admin/series/reorder")
        .json(&json!({"series_orders":[{"id":id2,"sort_order":0},{"id":id1,"sort_order":1}]}))
        .await;
    assert_eq!(res.status_code(), 200, "reorder series: {}", res.text());
}

/// Episodio: publish honra el published_at proporcionado en el body (RFC3339)
#[tokio::test]
async fn admin_api_episodes_publish_honors_published_at() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Crear serie primero
    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-pha","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201, "create series: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    // Crear episodio en estado draft
    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({
            "title":"Draft ep",
            "content_md":"hola",
            "status":"draft"
        }))
        .await;
    assert_eq!(e.status_code(), 201, "create episode: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    // Publicar con published_at específico (RFC3339)
    let res = server
        .post(&format!("/api/admin/episodes/{ep_id}/publish"))
        .json(&json!({"published_at":"2026-01-15T10:00:00Z"}))
        .await;
    assert_eq!(res.status_code(), 200, "publish: {}", res.text());
    let published: serde_json::Value = res.json();
    assert_eq!(published["status"], "published");
    // El published_at proporcionado debe ser el que devolvemos, no "now"
    assert_eq!(
        published["published_at"].as_str(),
        Some("2026-01-15T10:00:00Z"),
        "published_at debe ser el valor proporcionado, no ahora"
    );
}

/// Serie: slugs con prefijos reservados sitemap/feed rechazados (400)
#[tokio::test]
async fn admin_api_series_reserved_slug_prefix_rejected() {
    let slugs_to_test: &[&str] = &[
        "sitemap-podcast",
        "feed2",
        "sitemap",
        "feed",
        // estos deberían pasar (no prefijos)
        "sitemap-extra",
        "feed-old",
    ];

    for slug in slugs_to_test {
        let (mut server, _dir, _db, settings) = create_test_server().await;
        auth_cookie(&mut server, &settings);

        let res = server
            .post("/api/admin/series")
            .json(&json!({ "slug": *slug, "title": "Test", "type": "post" }))
            .await;
        // Los prefijos sitemap y feed siempre deben dar 400
        // Exactos ya los testa admin_api_series_reserved_slug_rejected
        // Los prefijos nuevos los testa este test
        if *slug == "sitemap" || *slug == "feed" {
            // Exactos: ya probados por el test existente, esperamos 400
            assert_eq!(
                res.status_code().as_u16(),
                400,
                "slug reservado exacto '{}' debe dar 400, got {}: {}",
                slug,
                res.status_code(),
                res.text()
            );
        } else {
            // Prefijos: el nuevo comportamiento debe rechazarlos también
            assert_eq!(
                res.status_code().as_u16(),
                400,
                "slug con prefijo '{}' debe dar 400, got {}: {}",
                slug,
                res.status_code(),
                res.text()
            );
        }
    }
}

/// Serie: slugs reservados rechazados (400)
#[tokio::test]
async fn admin_api_series_reserved_slug_rejected() {
    let reserved_slugs: &[&str] = &[
        "contacto", "search", "admin", "sitemap", "feed", "health", "inbox", "mcp",
    ];

    for slug in reserved_slugs {
        let (mut server, _dir, _db, settings) = create_test_server().await;
        auth_cookie(&mut server, &settings);

        let res = server
            .post("/api/admin/series")
            .json(&json!({ "slug": *slug, "title": "Test", "type": "post" }))
            .await;
        assert_eq!(
            res.status_code().as_u16(),
            400,
            "slug reservado '{}' debe dar 400, got {}: {}",
            slug,
            res.status_code(),
            res.text()
        );
    }
}

// -------------------------------------------------------
// Episodios: CRUD + publish + reorder; número/season
// -------------------------------------------------------

/// Episodio: creación genera número automáticamente (spec scenario)
#[tokio::test]
async fn admin_api_episodes_create_auto_number() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Crear serie primero
    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"pod","title":"Podcast","type":"podcast"}))
        .await;
    assert_eq!(s.status_code(), 201, "create series: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    // Crear 3 episodios previos con número explícito
    for n in 1..=3 {
        let r = server
            .post(&format!("/api/admin/series/{series_id}/episodes"))
            .json(&json!({
                "title": format!("Ep {n}"),
                "number": n,
                "content_md": "x",
                "meta": {"audio": {"url": "https://example.com/a.mp3", "mime_type":"audio/mpeg", "bytes": 1, "duration_seconds": 10}}
            }))
            .await;
        assert_eq!(r.status_code(), 201, "seed ep {n}: {}", r.text());
    }

    // Crear sin number -> debe auto-asignar 4
    let res = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({
            "title": "Ep auto",
            "content_md": "contenido",
            "meta": {"audio": {"url": "https://example.com/a.mp3", "mime_type":"audio/mpeg", "bytes": 1, "duration_seconds": 10}}
        }))
        .await;
    assert_eq!(res.status_code(), 201, "create auto-number: {}", res.text());
    let ep: serde_json::Value = res.json();
    assert_eq!(ep["number"], 4);
    assert_eq!(ep["season"], 1);
    assert!(
        !ep["slug"].as_str().unwrap_or("").is_empty(),
        "slug auto-generado"
    );
}

/// episode-editor-redesign: resolución de episodio por slug de serie + slug de
/// episodio, con vecinos prev/next por orden temporada→número (sin-envolver).
#[tokio::test]
async fn admin_api_episode_get_by_slugs() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"mi-serie","title":"Mi serie","type":"podcast"}))
        .await;
    assert_eq!(s.status_code(), 201, "create series: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    // Seed: S1N1 ep-uno, S1N2 ep-dos, S2N3 ep-tres. `number` es UNIQUE por
    // serie (no por temporada), así que los números son globales y crecientes.
    for (slug, title, season, number) in [
        ("ep-uno", "Ep uno", 1i32, 1i32),
        ("ep-dos", "Ep dos", 1, 2),
        ("ep-tres", "Ep tres", 2, 3),
    ] {
        let r = server
            .post(&format!("/api/admin/series/{series_id}/episodes"))
            .json(&json!({
                "title": title,
                "slug": slug,
                "season": season,
                "number": number,
                "content_md": "x",
                "meta": {"audio": {"url": "https://example.com/a.mp3", "mime_type": "audio/mpeg", "bytes": 1, "duration_seconds": 10}}
            }))
            .await;
        assert_eq!(r.status_code(), 201, "seed {slug}: {}", r.text());
    }

    // Episodio del medio: prev = ep-uno (T1N1), next = ep-tres (T2N1).
    let res = server
        .get("/api/admin/episodes/by-slug/mi-serie/ep-dos")
        .await;
    assert_eq!(res.status_code(), 200, "by-slug ep-dos: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["episode"]["slug"], "ep-dos");
    assert_eq!(body["episode"]["title"], "Ep dos");
    assert_eq!(body["prev"]["slug"], "ep-uno");
    assert_eq!(body["prev"]["season"], 1);
    assert_eq!(body["prev"]["number"], 1);
    assert_eq!(body["next"]["slug"], "ep-tres");
    assert_eq!(body["next"]["season"], 2);
    assert_eq!(body["next"]["number"], 3);

    // Primer episodio: prev = null.
    let res = server
        .get("/api/admin/episodes/by-slug/mi-serie/ep-uno")
        .await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert!(body["prev"].is_null(), "prev del primero es null");
    assert_eq!(body["next"]["slug"], "ep-dos");

    // Último episodio: next = null.
    let res = server
        .get("/api/admin/episodes/by-slug/mi-serie/ep-tres")
        .await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert!(body["next"].is_null(), "next del último es null");
    assert_eq!(body["prev"]["slug"], "ep-dos");

    // Episodio inexistente → 404.
    let res = server
        .get("/api/admin/episodes/by-slug/mi-serie/no-existe")
        .await;
    assert_eq!(res.status_code(), 404);

    // Serie inexistente → 404.
    let res = server
        .get("/api/admin/episodes/by-slug/serie-mala/ep-dos")
        .await;
    assert_eq!(res.status_code(), 404);
}

/// Episodio: list por serie
#[tokio::test]
async fn admin_api_episodes_list_by_series() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-list","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let res = server
        .get(&format!("/api/admin/series/{series_id}/episodes"))
        .await;
    assert_eq!(res.status_code(), 200, "list episodes: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body["items"].is_array() || body.is_array());
}

/// #120: paginación real, filtros y orden en el listado de episodios.
#[tokio::test]
async fn admin_api_episodes_list_pagination_filters_sort() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"pg-eps","title":"PG_eps","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    // 12 episodios en la serie: temporadas 1 y 2 con números 1-7 y 8-12
    // (UNIQUE(series_id, number): los números son únicos por serie).
    let titles = [
        "Docker desde cero",
        "Podcast semanal",
        "Kubernetes advanced",
        "Rust para principiantes",
        "Historia de Linux",
        "Docker compose",
        "Terminal tricks",
        "Zsh configuration",
        "Git workflows",
        "Podcast especial",
        "Neovim setup",
        "Servicio casero",
    ];
    let mut idx = 0usize;
    for (season, from, to) in [(1i32, 1i32, 7i32), (2, 8, 12)] {
        for number in from..=to {
            let res = server
                .post(&format!("/api/admin/series/{series_id}/episodes"))
                .json(&json!({
                    "title": titles[idx],
                    "season": season,
                    "number": number,
                }))
                .await;
            assert_eq!(res.status_code(), 201, "create ep {idx}: {}", res.text());
            idx += 1;
        }
    }

    // Página 1: limit=10 → 10 items, total 12.
    let res = server
        .get(&format!(
            "/api/admin/series/{series_id}/episodes?limit=10&offset=0"
        ))
        .await;
    assert_eq!(res.status_code(), 200, "list p1: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["items"].as_array().unwrap().len(), 10);
    assert_eq!(body["total"], 12, "total real = 12");

    // Página 2: offset=10 → 2 items, total 12.
    let res = server
        .get(&format!(
            "/api/admin/series/{series_id}/episodes?limit=10&offset=10"
        ))
        .await;
    let body: serde_json::Value = res.json();
    assert_eq!(body["items"].as_array().unwrap().len(), 2);
    assert_eq!(body["total"], 12);

    // Orden por defecto: number ASC (identidad editorial) → primero (1, 1).
    let res = server
        .get(&format!("/api/admin/series/{series_id}/episodes?limit=100"))
        .await;
    let body: serde_json::Value = res.json();
    let first = &body["items"][0];
    assert_eq!(first["season"], 1);
    assert_eq!(first["number"], 1);
    let last = &body["items"][11];
    assert_eq!(last["season"], 2);
    assert_eq!(last["number"], 12);

    // Orden explícito season DESC → primero (2, 12).
    let res = server
        .get(&format!(
            "/api/admin/series/{series_id}/episodes?sort=season&order=desc"
        ))
        .await;
    let body: serde_json::Value = res.json();
    let first = &body["items"][0];
    assert_eq!(first["season"], 2);
    assert_eq!(first["number"], 12);

    // Filtro por temporada.
    let res = server
        .get(&format!("/api/admin/series/{series_id}/episodes?season=2"))
        .await;
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 5);
    assert!(body["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|e| e["season"] == 2));

    // Filtro por título case-insensitive.
    let res = server
        .get(&format!("/api/admin/series/{series_id}/episodes?q=DOCKER"))
        .await;
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 2, "dos títulos contienen 'docker'");
    assert!(body["items"].as_array().unwrap().iter().all(|e| e["title"]
        .as_str()
        .unwrap_or("")
        .to_lowercase()
        .contains("docker")));

    // Orden explícito por título ascendente.
    let res = server
        .get(&format!(
            "/api/admin/series/{series_id}/episodes?sort=title&order=asc"
        ))
        .await;
    let body: serde_json::Value = res.json();
    let titles_asc: Vec<&str> = body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["title"].as_str().unwrap_or(""))
        .collect();
    let mut sorted = titles_asc.clone();
    sorted.sort_unstable();
    assert_eq!(titles_asc, sorted, "orden asc por título");

    // Sort inválido → default sin error (200).
    let res = server
        .get(&format!(
            "/api/admin/series/{series_id}/episodes?sort=no_existe&order=lateral"
        ))
        .await;
    assert_eq!(res.status_code(), 200, "sort inválido no debe dar error");
}

/// Episodio: publish establece published_at y status (spec scenario)
#[tokio::test]
async fn admin_api_episodes_publish() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-pub","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Draft ep","content_md":"hola","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201, "create episode: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server
        .post(&format!("/api/admin/episodes/{ep_id}/publish"))
        .json(&json!({"published_at":"now"}))
        .await;
    assert_eq!(res.status_code(), 200, "publish: {}", res.text());
    let published: serde_json::Value = res.json();
    assert_eq!(published["status"], "published");
    assert!(published["published_at"].is_string());
}

/// Episodio: reorder actualiza sort_order (spec scenario)
#[tokio::test]
async fn admin_api_episodes_reorder() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-re","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let mut ids: Vec<i64> = Vec::new();
    for n in 1..=3 {
        let e = server
            .post(&format!("/api/admin/series/{series_id}/episodes"))
            .json(&json!({"title":format!("E{n}"),"number":n,"content_md":"x"}))
            .await;
        assert_eq!(e.status_code(), 201);
        let ep: serde_json::Value = e.json();
        ids.push(ep["id"].as_i64().unwrap());
    }

    let res = server
        .post("/api/admin/episodes/reorder")
        .json(&json!({"episode_orders":[
            {"id": ids[2], "sort_order": 0},
            {"id": ids[0], "sort_order": 1},
            {"id": ids[1], "sort_order": 2}
        ]}))
        .await;
    assert_eq!(res.status_code(), 200, "reorder: {}", res.text());

    let list = server
        .get(&format!("/api/admin/series/{series_id}/episodes"))
        .await;
    assert_eq!(list.status_code(), 200);
    let body: serde_json::Value = list.json();
    let items = body["items"].as_array().cloned().unwrap_or_default();
    assert!(items.len() >= 3);
    // Primer elemento debe ser el que movimos a sort_order 0
    assert_eq!(items[0]["id"].as_i64().unwrap(), ids[2]);
}

/// Episodio: podcast requiere meta de audio (spec scenario)
#[tokio::test]
async fn admin_api_episodes_podcast_requires_audio_meta() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"pod-audio","title":"Podcast","type":"podcast"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let res = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({
            "title": "Ep sin audio",
            "content_md": "x",
            "meta": {"audio": null}
        }))
        .await;
    assert_eq!(
        res.status_code(),
        400,
        "podcast sin audio debe dar 400: {}",
        res.text()
    );
    let body: serde_json::Value = res.json();
    let msg = body["error"].as_str().unwrap_or("").to_lowercase();
    assert!(msg.contains("audio"), "error debe mencionar audio: {}", msg);
}

/// Episodio: show requiere meta de video (spec scenario)
#[tokio::test]
async fn admin_api_episodes_show_requires_video_meta() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"show-vid","title":"Show","type":"show"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let res = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({
            "title": "Ep sin video",
            "content_md": "x",
            "meta": {"video": null}
        }))
        .await;
    assert_eq!(
        res.status_code(),
        400,
        "show sin video debe dar 400: {}",
        res.text()
    );
    let body: serde_json::Value = res.json();
    let msg = body["error"].as_str().unwrap_or("").to_lowercase();
    assert!(msg.contains("video"), "error debe mencionar video: {}", msg);
}

/// Episodio: number y season explícitos
#[tokio::test]
async fn admin_api_episodes_number_season() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-ns","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let res = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({
            "title": "Test Episode",
            "number": 5,
            "season": 2,
            "content_md": "hola"
        }))
        .await;
    assert_eq!(
        res.status_code(),
        201,
        "create con number/season: {}",
        res.text()
    );
    let ep: serde_json::Value = res.json();
    assert_eq!(ep["number"], 5);
    assert_eq!(ep["season"], 2);
}

// -------------------------------------------------------
// Páginas: CRUD
// -------------------------------------------------------

/// Página: CRUD completo (spec scenario Gestión de páginas)
#[tokio::test]
async fn admin_api_pages_crud() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // CREATE
    let res = server
        .post("/api/admin/pages")
        .json(&json!({
            "slug": "sobre-mi",
            "title": "Sobre mí",
            "content_md": "# Hola",
            "template": "page.html.j2",
            "status": "draft"
        }))
        .await;
    assert_eq!(res.status_code(), 201, "create page: {}", res.text());
    let created: serde_json::Value = res.json();
    let id = created["id"].as_i64().unwrap();
    assert_eq!(created["slug"], "sobre-mi");

    // LIST
    let res = server.get("/api/admin/pages?limit=10&offset=0").await;
    assert_eq!(res.status_code(), 200, "list pages: {}", res.text());
    let list: serde_json::Value = res.json();
    assert!(!list["items"].as_array().unwrap().is_empty());

    // GET
    let res = server.get(&format!("/api/admin/pages/{id}")).await;
    assert_eq!(res.status_code(), 200, "get page: {}", res.text());
    let got: serde_json::Value = res.json();
    assert_eq!(got["id"].as_i64().unwrap(), id);

    // UPDATE
    let res = server
        .put(&format!("/api/admin/pages/{id}"))
        .json(&json!({
            "slug": "sobre-mi",
            "title": "Sobre mí actualizado",
            "content_md": "# Hola 2",
            "template": "page.html.j2",
            "status": "published"
        }))
        .await;
    assert_eq!(res.status_code(), 200, "update page: {}", res.text());
    let updated: serde_json::Value = res.json();
    assert_eq!(updated["title"], "Sobre mí actualizado");

    // DELETE
    let res = server.delete(&format!("/api/admin/pages/{id}")).await;
    assert!(
        res.status_code() == 200 || res.status_code() == 204,
        "delete page: {}",
        res.text()
    );
}

/// Paginación real en backend para /api/admin/pages: limit/offset aplicados
/// y total real (mismo patrón que series #117). Bug reportado: el backend
/// devolvía TODAS las páginas ignorando limit/offset (total = items.len()),
/// así que la UI mostraba >10 filas y «saltar de página» no cambiaba nada.
#[tokio::test]
async fn admin_api_pages_list_pagination() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Limpiar páginas sembradas por la migración para partir de cero.
    sqlx::query("DELETE FROM pages")
        .execute(&db.write_pool)
        .await
        .unwrap();

    // 12 páginas: 4 published + 8 draft.
    for i in 0..12 {
        let status = if i < 4 { "published" } else { "draft" };
        let res = server
            .post("/api/admin/pages")
            .json(&json!({
                "slug": format!("pg-{i}"),
                "title": format!("Página {i}"),
                "content_md": "# Hola",
                "template": "page.html",
                "status": status,
            }))
            .await;
        assert_eq!(res.status_code(), 201, "create pg-{i}: {}", res.text());
    }

    // Página 1: limit=10 → 10 items, total 12.
    let res = server.get("/api/admin/pages?limit=10&offset=0").await;
    assert_eq!(res.status_code(), 200, "list p1: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(
        body["items"].as_array().unwrap().len(),
        10,
        "página 1: 10 items (el backend debe aplicar LIMIT)"
    );
    assert_eq!(body["total"], 12, "total real = 12");

    // Página 2: offset=10 → 2 items, total 12.
    let res = server.get("/api/admin/pages?limit=10&offset=10").await;
    assert_eq!(res.status_code(), 200, "list p2: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(
        body["items"].as_array().unwrap().len(),
        2,
        "página 2: 2 items (el backend debe aplicar OFFSET)"
    );
    assert_eq!(body["total"], 12);

    // Filtro por status: el COUNT también debe respetar el filtro.
    let res = server
        .get("/api/admin/pages?status=published&limit=10&offset=0")
        .await;
    assert_eq!(res.status_code(), 200, "list published: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["items"].as_array().unwrap().len(), 4);
    assert_eq!(body["total"], 4, "total con status=published = 4");
    assert!(body["items"]
        .as_array()
        .unwrap()
        .iter()
        .all(|p| p["status"] == "published"));
}

/// Filtro por título (`q`) en /api/admin/pages: LIKE (case-insensitive en
/// ASCII) sobre el título; el `total` respeta el filtro y se combina con la
/// paginación. La caja «Filtrar por título» del frontend manda `q`.
#[tokio::test]
async fn admin_api_pages_list_title_filter() {
    let (mut server, _dir, db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    sqlx::query("DELETE FROM pages")
        .execute(&db.write_pool)
        .await
        .unwrap();

    for (slug, title) in [
        ("p-ubuntu", "Ubuntu tutorial"),
        ("p-fedora", "Fedora guide"),
        ("p-ubuntu-server", "Ubuntu Server install"),
        ("p-arch", "Arch install"),
    ] {
        let res = server
            .post("/api/admin/pages")
            .json(&json!({
                "slug": slug,
                "title": title,
                "content_md": "# x",
                "template": "page.html",
                "status": "draft",
            }))
            .await;
        assert_eq!(res.status_code(), 201, "create {slug}: {}", res.text());
    }

    // q=ubuntu → 2 coincidencias (case-insensitive: "Ubuntu …").
    let res = server
        .get("/api/admin/pages?q=ubuntu&limit=10&offset=0")
        .await;
    assert_eq!(res.status_code(), 200, "list q=ubuntu: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(
        body["items"].as_array().unwrap().len(),
        2,
        "q=ubuntu → 2 items"
    );
    assert_eq!(body["total"], 2, "total con q=ubuntu = 2");
    assert!(body["items"].as_array().unwrap().iter().all(|p| p["title"]
        .as_str()
        .unwrap()
        .to_lowercase()
        .contains("ubuntu")));

    // q inexistente → 0 items, total 0.
    let res = server
        .get("/api/admin/pages?q=zzznope&limit=10&offset=0")
        .await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    assert_eq!(body["items"].as_array().unwrap().len(), 0);
    assert_eq!(body["total"], 0);
}

/// Página: GET inexistente devuelve 404 (ruta debe existir)
#[tokio::test]
async fn admin_api_pages_get_not_found() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res = server.get("/api/admin/pages/999999").await;
    // Cuando el endpoint exista, debe ser 404 por recurso inexistente.
    // Hoy será 404 por ruta inexistente también; pero aceptamos 404 como señal.
    // Para hacerlo RED real, verificamos también el listado:
    let list = server.get("/api/admin/pages").await;
    assert_eq!(
        list.status_code(),
        200,
        "pages list debe existir: {}",
        list.text()
    );
    assert_eq!(res.status_code(), 404);
}

// -------------------------------------------------------
// Comentarios: list, approve, spam, reply (hilo con parent_id), delete
// -------------------------------------------------------

/// Comentarios: listado filtra por status y episode_id (spec scenario)
#[tokio::test]
async fn admin_api_comments_list_filter_status_episode() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res = server
        .get("/api/admin/comments?status=pending&episode_id=5")
        .await;
    assert_eq!(res.status_code(), 200, "list comments: {}", res.text());
    let body: serde_json::Value = res.json();
    // Paginado: debe tener items y total (o estructura paginada)
    assert!(
        body["items"].is_array(),
        "debe devolver items paginados: {}",
        body
    );
    assert!(body["total"].is_number(), "debe devolver total: {}", body);
    // Todos los items devueltos deben ser pending y del episodio 5
    for item in body["items"].as_array().unwrap() {
        assert_eq!(item["status"], "pending");
        assert_eq!(item["episode_id"].as_i64().unwrap(), 5);
    }
}

/// Comentarios: approve (moderación)
#[tokio::test]
async fn admin_api_comments_approve() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Intentamos aprobar un comentario inexistente: la ruta debe existir.
    // Si el endpoint existe, responderá 404 por recurso, no por ruta (pero la ruta puede ser la misma).
    // Para verificar existencia real, comprobamos que el list funciona y que approve responde 404 de recurso.
    let res = server.put("/api/admin/comments/999999/approve").await;
    // Endpoint existente devuelve 404 (recurso no encontrado) con cuerpo de error JSON
    assert_eq!(
        res.status_code(),
        404,
        "approve missing comment: {}",
        res.text()
    );
    let body: serde_json::Value = res.json();
    assert!(body["error"].is_string() || body["message"].is_string());
}

/// Comentarios: spam (moderación)
#[tokio::test]
async fn admin_api_comments_spam() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res = server.put("/api/admin/comments/999999/spam").await;
    assert_eq!(
        res.status_code(),
        404,
        "spam missing comment: {}",
        res.text()
    );
}

/// Comentarios: reply crea hilo con parent_id
#[tokio::test]
async fn admin_api_comments_reply() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Responder a comentario inexistente -> 404 de recurso (endpoint existe)
    let res = server
        .post("/api/admin/comments/999999/reply")
        .json(&json!({ "content_md": "Respuesta", "author_name": "Admin" }))
        .await;
    assert_eq!(
        res.status_code(),
        404,
        "reply missing comment: {}",
        res.text()
    );
}

/// Comentarios: delete
#[tokio::test]
async fn admin_api_comments_delete() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res = server.delete("/api/admin/comments/999999").await;
    assert_eq!(
        res.status_code(),
        404,
        "delete missing comment: {}",
        res.text()
    );
}

// -------------------------------------------------------
// Redirecciones: CRUD con pattern
// -------------------------------------------------------

/// Redirecciones: CRUD con pattern (spec scenario)
#[tokio::test]
async fn admin_api_redirects_crud_with_pattern() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // CREATE con pattern
    let res = server
        .post("/api/admin/redirects")
        .json(&json!({
            "from_path": "/podcast/atareao/episodio/{number}/",
            "to_path": "/blog/{slug}/",
            "status_code": 301,
            "pattern": "episodio/{number}",
            "series_id": 1
        }))
        .await;
    assert_eq!(res.status_code(), 201, "create redirect: {}", res.text());
    let created: serde_json::Value = res.json();
    let id = created["id"].as_str().unwrap().to_string();
    // pattern debe persistirse
    assert_eq!(created["pattern"], "episodio/{number}");
    assert_eq!(created["series_id"], 1);

    // LIST
    let res = server.get("/api/admin/redirects?limit=10&offset=0").await;
    assert_eq!(res.status_code(), 200);
    let list: serde_json::Value = res.json();
    assert!(list["total"].as_i64().unwrap() >= 1);

    // GET
    let res = server.get(&format!("/api/admin/redirects/{id}")).await;
    assert_eq!(res.status_code(), 200);
    let got: serde_json::Value = res.json();
    assert_eq!(got["pattern"], "episodio/{number}");

    // UPDATE
    let res = server
        .put(&format!("/api/admin/redirects/{id}"))
        .json(&json!({
            "from_path": "/podcast/atareao/episodio/{number}/",
            "to_path": "/blog/{number}-{slug}/",
            "status_code": 301,
            "pattern": "episodio/{number}",
            "series_id": 1
        }))
        .await;
    assert_eq!(res.status_code(), 200, "update redirect: {}", res.text());
    let updated: serde_json::Value = res.json();
    assert_eq!(updated["to_path"], "/blog/{number}-{slug}/");

    // DELETE
    let res = server.delete(&format!("/api/admin/redirects/{id}")).await;
    assert_eq!(res.status_code(), 200, "delete redirect: {}", res.text());
}

/// Redirecciones: GET inexistente 404
#[tokio::test]
async fn admin_api_redirects_get_not_found() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let res = server.get("/api/admin/redirects/no-existe").await;
    assert_eq!(res.status_code(), 404);
}

// -------------------------------------------------------
// Settings: GET devuelve secretos enmascarados; PUT conserva valor previo
// -------------------------------------------------------

/// Settings: GET nunca devuelve secretos en claro (spec scenario)
#[tokio::test]
async fn admin_api_settings_get_masked_secrets() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Primero guardar un secreto para tener valor configurado
    let put = server
        .put("/api/admin/settings")
        .json(&json!({
            "valet.api_key": "super-secret-pass",
            "mastodon.access_token": "mastodon-secret-token"
        }))
        .await;
    assert_eq!(put.status_code(), 200, "put settings: {}", put.text());

    let res = server.get("/api/admin/settings").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();

    // Buscar valet.api_key (secreto) en la categoría valet
    let valet_entry = body["categories"]["valet"]
        .as_array()
        .and_then(|arr| arr.iter().find(|v| v["key"] == "valet.api_key"));
    let entry = valet_entry.expect("valet.api_key debe aparecer en la respuesta");
    let val = entry["value"].as_str().unwrap_or("");
    assert_ne!(
        val, "super-secret-pass",
        "valet.api_key no debe devolverse en claro"
    );
    assert!(
        val == "•••" || val.is_empty() || val == "********",
        "valet.api_key debe estar enmascarado: {}",
        val
    );
    assert_eq!(
        entry["has_value"], true,
        "valet.api_key debe indicar has_value true"
    );

    let mastodon_entry = body["categories"]["mastodon"]
        .as_array()
        .and_then(|arr| arr.iter().find(|v| v["key"] == "mastodon.access_token"));
    if let Some(entry) = mastodon_entry {
        let val = entry["value"].as_str().unwrap_or("");
        assert_ne!(
            val, "mastodon-secret-token",
            "mastodon_access_token no debe devolverse en claro"
        );
        assert_eq!(entry["has_value"], true);
    }
}

/// Settings: PUT conserva valor previo si se guarda el campo enmascarado sin tocar
#[tokio::test]
async fn admin_api_settings_put_preserves_masked_secret() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Guardar secreto real
    let put1 = server
        .put("/api/admin/settings")
        .json(&json!({"valet.api_key": "original-secret"}))
        .await;
    assert_eq!(put1.status_code(), 200);

    // Guardar de nuevo enviando la máscara (usuario no tocó el campo)
    let put2 = server
        .put("/api/admin/settings")
        .json(&json!({"valet.api_key": "•••"}))
        .await;
    assert_eq!(put2.status_code(), 200, "put masked: {}", put2.text());

    // Verificar que el secreto original se conserva (no se sobreescribió con la máscara)
    // Lo comprobamos indirectamente: si guardamos otro setting no-secreto y leemos,
    // el has_value de valet.api_key debe seguir siendo true.
    let res = server.get("/api/admin/settings").await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    let valet_entry = body["categories"]["valet"]
        .as_array()
        .and_then(|arr| arr.iter().find(|v| v["key"] == "valet.api_key"));
    let entry = valet_entry.expect("valet.api_key debe aparecer en la respuesta");
    assert_eq!(
        entry["has_value"], true,
        "secreto original debe conservarse tras guardar máscara"
    );
    let val = entry["value"].as_str().unwrap_or("");
    assert_ne!(
        val, "•••",
        "no debe persistirse la máscara literal como valor"
    );
}

// -------------------------------------------------------
// Episodios: update y delete
// -------------------------------------------------------

/// Episodio: update con validaciones de slug y meta
#[tokio::test]
async fn admin_api_episodes_update() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Crear serie podcast
    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"pod-update","title":"Podcast","type":"podcast"}))
        .await;
    assert_eq!(s.status_code(), 201, "create series: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    // Crear episodio
    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({
            "title":"Ep original",
            "content_md":"contenido original",
            "status":"draft",
            "seo_title":"Original SEO",
            "seo_description":"Original description",
            "meta":{"audio":{"url":"https://example.com/a.mp3","mime_type":"audio/mpeg","bytes":1,"duration_seconds":10}}
        }))
        .await;
    assert_eq!(e.status_code(), 201, "create episode: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    // Actualizar episodio con nuevos datos
    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({
            "title":"Ep actualizado",
            "content_md":"contenido actualizado",
            "status":"published",
            "seo_title":"Updated SEO",
            "seo_description":"Updated description",
            "meta":{"audio":{"url":"https://example.com/a.mp3","mime_type":"audio/mpeg","bytes":1,"duration_seconds":10}}
        }))
        .await;
    assert_eq!(res.status_code(), 200, "update episode: {}", res.text());
    let updated: serde_json::Value = res.json();
    assert_eq!(updated["title"], "Ep actualizado");
    assert_eq!(updated["status"], "published");
    assert_eq!(updated["seo_title"], "Updated SEO");

    // Verificar que la lectura posterior refleja los cambios (GET episodio)
    let get_res = server.get(&format!("/api/admin/episodes/{ep_id}")).await;
    assert_eq!(
        get_res.status_code(),
        200,
        "get episode after update: {}",
        get_res.text()
    );
    let got: serde_json::Value = get_res.json();
    assert_eq!(got["title"], "Ep actualizado");
    assert_eq!(got["status"], "published");
    assert_eq!(got["seo_title"], "Updated SEO");
}

/// Episodio: update con slug reservado por prefijo → 400
#[tokio::test]
async fn admin_api_episodes_update_reserved_slug() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Crear serie
    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-reserv","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201, "create series: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    // Crear episodio
    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({
            "title":"Ep original",
            "content_md":"x",
            "status":"draft",
            "meta":{"audio":{"url":"https://example.com/a.mp3","mime_type":"audio/mpeg","bytes":1,"duration_seconds":10}}
        }))
        .await;
    assert_eq!(e.status_code(), 201, "create episode: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    // Actualizar con slug con prefijo reservado "feed" → debe dar 400
    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({
            "title":"Ep con slug reservado",
            "slug":"feed9",
            "content_md":"x",
            "status":"draft"
        }))
        .await;
    assert_eq!(
        res.status_code().as_u16(),
        400,
        "actualizar episodio con slug 'feed9' debe dar 400, got {}: {}",
        res.status_code(),
        res.text()
    );
}

/// Episodio: delete
#[tokio::test]
async fn admin_api_episodes_delete() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // Crear serie
    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-del","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201, "create series: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    // Crear episodio
    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({
            "title":"Ep a eliminar",
            "content_md":"x",
            "status":"draft",
            "meta":{"audio":{"url":"https://example.com/a.mp3","mime_type":"audio/mpeg","bytes":1,"duration_seconds":10}}
        }))
        .await;
    assert_eq!(e.status_code(), 201, "create episode: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    // Borrar episodio
    let res = server.delete(&format!("/api/admin/episodes/{ep_id}")).await;
    assert!(
        res.status_code() == 200 || res.status_code() == 204,
        "delete episode: {}",
        res.text()
    );
    let body: serde_json::Value = res.json();
    // El contrato de respuesta debe ser el mismo que delete_series/delete_page: { "ok": true }
    let ok = body["ok"].as_bool().unwrap_or(false);
    assert!(ok, "response body debe tener ok=true, got: {}", res.text());

    // Verificar que la lista ya no lo contiene
    let list = server
        .get(&format!("/api/admin/series/{series_id}/episodes"))
        .await;
    assert_eq!(
        list.status_code(),
        200,
        "list episodes after delete: {}",
        list.text()
    );
    let body: serde_json::Value = list.json();
    let items = body["items"].as_array().unwrap();
    let ep_ids: Vec<i64> = items.iter().map(|it| it["id"].as_i64().unwrap()).collect();
    assert!(
        !ep_ids.contains(&ep_id),
        "el episodio {} ya no debe estar en la lista después de delete",
        ep_id
    );
}

// -------------------------------------------------------
// Main function for cargo test
// -------------------------------------------------------

#[cfg(test)]
mod tests {

    // Agrupación: todos los tests son de integración HTTP
    // Se pueden ejecutar con: cargo test --test admin_api
}
