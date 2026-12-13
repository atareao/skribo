//! Tests de integración para content-posts (CRUD admin).

use axum_test::TestServer;
use serde_json::json;
use skribo::{config::AppConfig, db::Database, web::create_router};
use std::sync::Arc;
use tempfile::TempDir;

const SESSION_SECRET: &str = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

async fn auth_cookie(server: &mut TestServer, settings: &skribo::config::settings::SettingsStore) {
    settings
        .set_many(&[
            ("auth.session_secret", SESSION_SECRET, true, "auth", None),
            ("auth.admin_email", "admin@example.com", false, "auth", None),
            ("auth.setup_completed", "true", false, "auth", None),
        ])
        .await
        .unwrap();
    let value =
        skribo::api::auth::session_cookie_value("admin@example.com", SESSION_SECRET).unwrap();
    server.add_cookie(cookie::Cookie::new("skribo_session", value));
}

async fn create_test_server() -> (
    TestServer,
    Arc<TempDir>,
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
    // Marcar setup completado para que el wizard no interfiera
    sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
        .bind("auth.setup_completed")
        .bind("true")
        .bind(0)
        .bind("auth")
        .execute(&settings.write_pool)
        .await
        .unwrap();
    settings.reload().await.unwrap();

    let router = create_router(db, config, settings.clone()).await.unwrap();
    let server = TestServer::new(router);
    (server, dir, settings)
}

fn sample_post(slug: &str) -> serde_json::Value {
    json!({
        "slug": slug,
        "post_type": "post",
        "title": "Hola mundo",
        "summary": "Resumen",
        "content_md": "# Hola\n\nTexto con <script>alert(1)</script>.",
        "status": "draft",
        "visibility": "public"
    })
}

#[tokio::test]
async fn test_create_post_returns_uuid_v7_and_timestamps() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/posts")
        .json(&sample_post("hola-mundo"))
        .await;
    assert_eq!(res.status_code(), 201, "body: {}", res.text());

    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().expect("id should be a string");
    let uuid = uuid::Uuid::parse_str(id).expect("id should be a valid uuid");
    // UUID v7: version nibble is 7
    assert_eq!(uuid.get_version_num(), 7, "id must be UUID v7: {id}");

    assert!(
        body["created_at"].as_str().is_some(),
        "created_at must be set"
    );
    assert!(
        body["updated_at"].as_str().is_some(),
        "updated_at must be set"
    );
    assert_eq!(body["slug"], "hola-mundo");
    assert_eq!(body["post_type"], "post");
    // content_html precompilado y saneado
    let html = body["content_html"].as_str().unwrap_or("");
    assert!(
        html.contains("Hola"),
        "content_html should be rendered: {html}"
    );
    assert!(
        !html.contains("<script"),
        "content_html must be sanitized: {html}"
    );
}

#[tokio::test]
async fn test_duplicate_slug_same_type_returns_409() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res1 = server
        .post("/api/admin/posts")
        .json(&sample_post("dup-slug"))
        .await;
    assert_eq!(res1.status_code(), 201);

    let res2 = server
        .post("/api/admin/posts")
        .json(&sample_post("dup-slug"))
        .await;
    assert_eq!(res2.status_code(), 409, "body: {}", res2.text());
}

#[tokio::test]
async fn test_chapter_without_tutorial_id_returns_400() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let payload = json!({
        "slug": "cap-1",
        "post_type": "chapter",
        "title": "Capítulo 1",
        "content_md": "Contenido",
        "status": "draft",
        "visibility": "public"
    });
    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
}

#[tokio::test]
async fn test_create_post_roundtrip_template_name() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let mut payload = sample_post("page-con-plantilla");
    payload["post_type"] = json!("page");
    payload["template_name"] = json!("detail.html");

    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(res.status_code(), 201, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["template_name"], "detail.html");
    let id = body["id"].as_str().unwrap();

    let get = server.get(&format!("/api/admin/posts/{id}")).await;
    assert_eq!(get.status_code(), 200, "body: {}", get.text());
    let got: serde_json::Value = get.json();
    assert_eq!(got["template_name"], "detail.html");
}

#[tokio::test]
async fn test_create_post_rejects_template_name_outside_allowlist() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let mut payload = sample_post("plantilla-mala");
    payload["template_name"] = json!("../../evil.html");

    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    let err = body["error"].as_str().unwrap_or_default();
    assert!(
        err.contains("template_name") || err.contains("plantilla"),
        "error inesperado: {body}"
    );
}

#[tokio::test]
async fn test_create_post_allows_null_template_name() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let mut payload = sample_post("sin-plantilla");
    payload["template_name"] = serde_json::Value::Null;

    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(res.status_code(), 201, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert!(body.get("template_name").is_none() || body["template_name"].is_null());
}

#[tokio::test]
async fn test_create_post_rejects_non_selectable_but_allowlisted_template() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    // home.html está en la allowlist embebida pero NO es de detalle seleccionable.
    let mut payload = sample_post("home-no-seleccionable");
    payload["template_name"] = json!("home.html");
    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    let err = body["error"].as_str().unwrap_or_default();
    assert!(
        err.contains("no es una plantilla de detalle seleccionable"),
        "error inesperado: {err}"
    );
}

#[tokio::test]
async fn test_create_post_rejects_template_name_for_non_detail_post_type() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let mut payload = sample_post("tutorial-con-template");
    payload["post_type"] = json!("tutorial");
    payload["template_name"] = json!("detail.html");
    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    let err = body["error"].as_str().unwrap_or_default();
    assert!(
        err.contains("solo se admite en posts de tipo post/page/note"),
        "error inesperado: {err}"
    );
}

#[tokio::test]
async fn test_create_post_empty_template_name_normalizes_to_null() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let mut payload = sample_post("tpl-vacio");
    payload["template_name"] = json!("   ");
    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(res.status_code(), 201, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    let id = body["id"].as_str().unwrap();
    assert!(
        body.get("template_name").is_none() || body["template_name"].is_null(),
        "espacios deben normalizarse a NULL: {body}"
    );

    let get = server.get(&format!("/api/admin/posts/{id}")).await;
    let got: serde_json::Value = get.json();
    assert!(
        got.get("template_name").is_none() || got["template_name"].is_null(),
        "get debe devolver None tras normalizar: {got}"
    );
}

#[tokio::test]
async fn test_update_post_empty_template_name_normalizes_to_null() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let mut payload = sample_post("tpl-vacio-upd");
    payload["template_name"] = json!("detail.html");
    let res = server.post("/api/admin/posts").json(&payload).await;
    assert_eq!(res.status_code(), 201, "body: {}", res.text());
    let id = res.json::<serde_json::Value>()["id"]
        .as_str()
        .unwrap()
        .to_string();

    let mut upd_payload = sample_post("tpl-vacio-upd");
    upd_payload["template_name"] = json!("");
    let upd = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&upd_payload)
        .await;
    assert_eq!(upd.status_code(), 200, "body: {}", upd.text());
    let upd_body: serde_json::Value = upd.json();
    assert!(
        upd_body.get("template_name").is_none() || upd_body["template_name"].is_null(),
        "cadena vacía debe normalizarse a NULL: {upd_body}"
    );
}

#[tokio::test]
async fn test_delete_post_respects_fk_tutorial_id_set_null() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    // Crear tutorial
    let tutorial = json!({
        "slug": "mi-tutorial",
        "post_type": "tutorial",
        "title": "Tutorial",
        "content_md": "Intro",
        "status": "draft",
        "visibility": "public"
    });
    let t_res = server.post("/api/admin/posts").json(&tutorial).await;
    assert_eq!(t_res.status_code(), 201);
    let t_body: serde_json::Value = t_res.json();
    let tutorial_id = t_body["id"].as_str().unwrap().to_string();

    // Crear capítulo apuntando al tutorial
    let chapter = json!({
        "slug": "cap-1",
        "post_type": "chapter",
        "title": "Capítulo 1",
        "content_md": "Contenido",
        "status": "draft",
        "visibility": "public",
        "tutorial_id": tutorial_id
    });
    let c_res = server.post("/api/admin/posts").json(&chapter).await;
    assert_eq!(c_res.status_code(), 201, "body: {}", c_res.text());
    let c_body: serde_json::Value = c_res.json();
    let chapter_id = c_body["id"].as_str().unwrap().to_string();

    // Borrar tutorial
    let del = server
        .delete(&format!("/api/admin/posts/{tutorial_id}"))
        .await;
    assert_eq!(del.status_code(), 200, "body: {}", del.text());

    // El capítulo debe seguir existiendo con tutorial_id = null
    let get_chapter = server.get(&format!("/api/admin/posts/{chapter_id}")).await;
    assert_eq!(
        get_chapter.status_code(),
        200,
        "body: {}",
        get_chapter.text()
    );
    let ch: serde_json::Value = get_chapter.json();
    assert!(
        ch["tutorial_id"].is_null(),
        "tutorial_id should be NULL after parent delete: {ch}"
    );
}

#[tokio::test]
async fn test_list_posts_filters_and_pagination() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    for i in 0..3 {
        let p = json!({
            "slug": format!("post-{i}"),
            "post_type": "post",
            "title": format!("Post {i}"),
            "content_md": "x",
            "status": "draft",
            "visibility": "public"
        });
        let r = server.post("/api/admin/posts").json(&p).await;
        assert_eq!(r.status_code(), 201);
    }
    let page = json!({
        "slug": "about",
        "post_type": "page",
        "title": "About",
        "content_md": "y",
        "status": "published",
        "visibility": "public"
    });
    assert_eq!(
        server
            .post("/api/admin/posts")
            .json(&page)
            .await
            .status_code(),
        201
    );

    // Filtrar por post_type=post
    let res = server
        .get("/api/admin/posts?post_type=post&limit=2&offset=0")
        .await;
    assert_eq!(res.status_code(), 200);
    let body: serde_json::Value = res.json();
    let items = body["items"].as_array().expect("items array");
    assert_eq!(items.len(), 2);
    assert_eq!(body["total"].as_i64().unwrap(), 3);

    // Filtrar por status=published
    let res2 = server.get("/api/admin/posts?status=published").await;
    assert_eq!(res2.status_code(), 200);
    let body2: serde_json::Value = res2.json();
    let items2 = body2["items"].as_array().unwrap();
    assert_eq!(items2.len(), 1);
    assert_eq!(items2[0]["slug"], "about");
}

#[tokio::test]
async fn test_get_put_delete_post() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/posts")
        .json(&sample_post("crud-slug"))
        .await;
    assert_eq!(res.status_code(), 201);
    let created: serde_json::Value = res.json();
    let id = created["id"].as_str().unwrap();

    // GET
    let get = server.get(&format!("/api/admin/posts/{id}")).await;
    assert_eq!(get.status_code(), 200);
    let got: serde_json::Value = get.json();
    assert_eq!(got["slug"], "crud-slug");

    // PUT (actualiza y recompila content_html)
    let update = json!({
        "slug": "crud-slug",
        "post_type": "post",
        "title": "Título nuevo",
        "summary": "Resumen",
        "content_md": "## Nuevo\n\n<script>bad()</script> seguro",
        "status": "published",
        "visibility": "public"
    });
    let put = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&update)
        .await;
    assert_eq!(put.status_code(), 200, "body: {}", put.text());
    let updated: serde_json::Value = put.json();
    assert_eq!(updated["title"], "Título nuevo");
    assert_eq!(updated["status"], "published");
    assert!(
        updated["published_at"].as_str().is_some(),
        "published_at should be set on publish"
    );
    let html = updated["content_html"].as_str().unwrap_or("");
    assert!(html.contains("Nuevo"), "html should be recompiled: {html}");
    assert!(
        !html.contains("<script"),
        "html should be sanitized: {html}"
    );

    // DELETE
    let del = server.delete(&format!("/api/admin/posts/{id}")).await;
    assert_eq!(del.status_code(), 200);

    let get2 = server.get(&format!("/api/admin/posts/{id}")).await;
    assert_eq!(get2.status_code(), 404);
}

#[tokio::test]
async fn test_posts_endpoints_require_auth() {
    let (server, _dir, _settings) = create_test_server().await;
    let res = server.get("/api/admin/posts").await;
    assert_eq!(res.status_code(), 401);
}

#[tokio::test]
async fn test_list_posts_empty_db_returns_empty_items_and_zero_total() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server.get("/api/admin/posts").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["items"], serde_json::json!([]));
    assert_eq!(body["total"], 0);
}

#[tokio::test]
async fn test_put_nonexistent_post_returns_404() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let missing_id = uuid::Uuid::now_v7().to_string();
    let res = server
        .put(&format!("/api/admin/posts/{missing_id}"))
        .json(&sample_post("no-existe"))
        .await;
    assert_eq!(res.status_code(), 404, "body: {}", res.text());
}

#[tokio::test]
async fn test_list_posts_pagination_anomalous_values_are_clamped() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    for i in 0..2 {
        let p = json!({
            "slug": format!("p-{i}"),
            "post_type": "post",
            "title": format!("P {i}"),
            "content_md": "x",
            "status": "draft",
            "visibility": "public"
        });
        assert_eq!(
            server.post("/api/admin/posts").json(&p).await.status_code(),
            201
        );
    }

    // Contrato: limit <= 0 cae al default (20) y offset negativo se clampa a 0.
    let res = server.get("/api/admin/posts?limit=0&offset=-5").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 2);
    assert_eq!(body["items"].as_array().unwrap().len(), 2);
    assert_eq!(body["offset"], 0);
    assert_eq!(body["limit"], 20); // eco de la paginación efectiva, no del valor anómalo solicitado

    let res_neg = server.get("/api/admin/posts?limit=-1&offset=0").await;
    assert_eq!(res_neg.status_code(), 200, "body: {}", res_neg.text());
    let body_neg: serde_json::Value = res_neg.json();
    assert_eq!(body_neg["items"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn test_update_rejects_invalid_template_name_and_does_not_persist() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/posts")
        .json(&sample_post("update-plantilla-mala"))
        .await;
    assert_eq!(res.status_code(), 201, "body: {}", res.text());
    let created_body: serde_json::Value = res.json();
    let id = created_body["id"].as_str().unwrap().to_string();

    let mut payload = sample_post("update-plantilla-mala");
    payload["template_name"] = json!("no-existe.html");
    let upd = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&payload)
        .await;
    assert_eq!(upd.status_code(), 400, "body: {}", upd.text());

    let get = server.get(&format!("/api/admin/posts/{id}")).await;
    let got: serde_json::Value = get.json();
    assert!(
        got.get("template_name").is_none() || got["template_name"].is_null(),
        "no debió persistir template_name inválido: {got}"
    );
}

#[tokio::test]
async fn test_update_persists_and_clears_template_name() {
    let (mut server, _dir, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings).await;

    let res = server
        .post("/api/admin/posts")
        .json(&sample_post("update-plantilla-ok"))
        .await;
    assert_eq!(res.status_code(), 201, "body: {}", res.text());
    let created_body: serde_json::Value = res.json();
    let id = created_body["id"].as_str().unwrap().to_string();

    let mut payload = sample_post("update-plantilla-ok");
    payload["template_name"] = json!("podcast.html");
    let upd = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&payload)
        .await;
    assert_eq!(upd.status_code(), 200, "body: {}", upd.text());
    let upd_body: serde_json::Value = upd.json();
    assert_eq!(upd_body["template_name"], "podcast.html");

    let mut payload2 = sample_post("update-plantilla-ok");
    payload2["template_name"] = serde_json::Value::Null;
    let upd2 = server
        .put(&format!("/api/admin/posts/{id}"))
        .json(&payload2)
        .await;
    assert_eq!(upd2.status_code(), 200, "body: {}", upd2.text());
    let cleared: serde_json::Value = upd2.json();
    assert!(
        cleared.get("template_name").is_none() || cleared["template_name"].is_null(),
        "null debe limpiar template_name: {cleared}"
    );
}
