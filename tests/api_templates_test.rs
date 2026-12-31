//! Tests de integracion para la API admin de plantillas (Model B).

use axum_test::TestServer;
use skribo::{config::AppConfig, db::Database, web::create_router};
use std::sync::Arc;
use tempfile::TempDir;

const TEST_SESSION_SECRET: &str =
    "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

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
            (
                "auth.session_secret",
                TEST_SESSION_SECRET,
                true,
                "auth",
                None,
            ),
            ("auth.admin_email", "admin@example.com", false, "auth", None),
            ("auth.setup_completed", "true", false, "auth", None),
        ])
        .await
        .unwrap();
    let session =
        skribo::api::auth::session_cookie_value("admin@example.com", TEST_SESSION_SECRET).unwrap();
    let db_clone = db.clone();
    let router = create_router(db, config, settings).await.unwrap();
    let mut server = TestServer::new(router);
    server.add_cookie(cookie::Cookie::new("skribo_session", session));

    (server, dir, db_clone)
}

/// Crea una serie tipo "post" (blog) y devuelve su ID y slug.
async fn create_blog_series(server: &TestServer, slug: &str) -> (i64, String) {
    let response = server
        .post("/api/admin/series")
        .json(&serde_json::json!({
            "slug": slug,
            "type": "post",
            "title": "Blog",
            "status": "published"
        }))
        .await;
    response.assert_status(axum::http::StatusCode::CREATED);
    let json: serde_json::Value = response.json();
    (json["id"].as_i64().unwrap(), slug.to_string())
}

/// Crea un episodio en una serie y devuelve su slug.
async fn create_episode(server: &TestServer, series_id: i64, slug: &str, title: &str) -> String {
    let url = format!("/api/admin/series/{}/episodes", series_id);
    let response = server
        .post(&url)
        .json(&serde_json::json!({
            "slug": slug,
            "title": title,
            "content_md": format!("# {}

Contenido del episodio.", title),
            "status": "published"
        }))
        .await;
    response.assert_status(axum::http::StatusCode::CREATED);
    let json: serde_json::Value = response.json();
    json["slug"].as_str().unwrap().to_string()
}

/// Crea una pagina y devuelve su slug.
async fn create_page(server: &TestServer, slug: &str, title: &str) -> String {
    let response = server
        .post("/api/admin/pages")
        .json(&serde_json::json!({
            "slug": slug,
            "title": title,
            "content_md": format!("# {}

Contenido de la pagina.", title),
            "status": "published"
        }))
        .await;
    response.assert_status(axum::http::StatusCode::CREATED);
    let json: serde_json::Value = response.json();
    json["slug"].as_str().unwrap().to_string()
}

fn template_names(json: &serde_json::Value) -> Vec<String> {
    json["items"]
        .as_array()
        .expect("items array")
        .iter()
        .map(|i| i["name"].as_str().expect("name").to_string())
        .collect()
}

#[tokio::test]
async fn test_list_templates_returns_embedded_without_override() {
    let (server, _dir, _db) = create_test_server().await;
    let response = server.get("/api/admin/templates").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    let items = json["items"].as_array().unwrap();
    assert_eq!(items.len(), 13);
    for item in items {
        assert!(!item["has_override"].as_bool().unwrap_or(false), "{item}");
        assert!(item["current_version"].is_null(), "{item}");
        assert!(item["name"].as_str().unwrap().ends_with(".html"));
    }
    assert!(items
        .iter()
        .any(|i| i["name"].as_str().unwrap() == "base.html"));
    assert!(items
        .iter()
        .any(|i| i["name"].as_str().unwrap() == "detail.html"));
    assert!(items
        .iter()
        .any(|i| i["name"].as_str().unwrap() == "series.html"));
    assert!(items
        .iter()
        .any(|i| i["name"].as_str().unwrap() == "episode.html"));
}

#[tokio::test]
async fn test_list_templates_pagination_defaults_return_all_and_total() {
    let (server, _dir, _db) = create_test_server().await;
    let response = server.get("/api/admin/templates").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["total"].as_i64().unwrap(), 13, "{json}");
    assert_eq!(json["limit"].as_i64().unwrap(), 20, "{json}");
    assert_eq!(json["offset"].as_i64().unwrap(), 0, "{json}");
    let names = template_names(&json);
    assert_eq!(names.len(), 13, "{json}");
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted, "orden estable por name ASC: {names:?}");
}

#[tokio::test]
async fn test_list_templates_pagination_pages_are_disjoint_and_sum_to_total() {
    let (server, _dir, _db) = create_test_server().await;
    let first = server.get("/api/admin/templates?limit=2&offset=0").await;
    first.assert_status_ok();
    let first_json: serde_json::Value = first.json();
    assert_eq!(first_json["total"].as_i64().unwrap(), 13, "{first_json}");
    assert_eq!(first_json["limit"].as_i64().unwrap(), 2, "{first_json}");
    assert_eq!(first_json["offset"].as_i64().unwrap(), 0, "{first_json}");
    let first_names = template_names(&first_json);
    assert_eq!(first_names.len(), 2, "{first_json}");
    let second = server.get("/api/admin/templates?limit=2&offset=2").await;
    second.assert_status_ok();
    let second_json: serde_json::Value = second.json();
    assert_eq!(second_json["total"].as_i64().unwrap(), 13, "{second_json}");
    assert_eq!(second_json["limit"].as_i64().unwrap(), 2, "{second_json}");
    assert_eq!(second_json["offset"].as_i64().unwrap(), 2, "{second_json}");
    let second_names = template_names(&second_json);
    assert_eq!(second_names.len(), 2, "{second_json}");
    assert!(
        second_names.iter().all(|n| !first_names.contains(n)),
        "paginas disjuntas: {first_names:?} vs {second_names:?}"
    );
    let mut all = first_names;
    all.extend(second_names);
    for offset in [4, 6, 8, 10, 12] {
        let url = format!("/api/admin/templates?limit=2&offset={}", offset);
        let page = server.get(&url).await;
        page.assert_status_ok();
        let page_json: serde_json::Value = page.json();
        assert_eq!(page_json["total"].as_i64().unwrap(), 13, "{page_json}");
        let page_names = template_names(&page_json);
        let total = page_json["total"].as_i64().unwrap();
        let expected_len = (total - offset).min(2) as usize;
        assert_eq!(page_names.len(), expected_len, "{page_json}");
        assert!(
            page_names.iter().all(|n| !all.contains(n)),
            "pagina offset={} disjunta: {page_names:?} vs {all:?}",
            offset
        );
        all.extend(page_names);
    }
    assert_eq!(all.len(), 13, "las paginas suman el total: {all:?}");
    let full = server.get("/api/admin/templates").await;
    full.assert_status_ok();
    let full_json: serde_json::Value = full.json();
    assert_eq!(all, template_names(&full_json));
}

#[tokio::test]
async fn test_list_templates_pagination_clamps_anomalous_values() {
    let (server, _dir, _db) = create_test_server().await;
    for limit in ["0", "-5"] {
        let url = format!("/api/admin/templates?limit={}", limit);
        let response = server.get(&url).await;
        response.assert_status_ok();
        let json: serde_json::Value = response.json();
        assert_eq!(
            json["limit"].as_i64().unwrap(),
            20,
            "limit={}: {{json}}",
            limit
        );
        assert_eq!(
            json["offset"].as_i64().unwrap(),
            0,
            "limit={}: {{json}}",
            limit
        );
        assert_eq!(
            json["total"].as_i64().unwrap(),
            13,
            "limit={}: {{json}}",
            limit
        );
        assert_eq!(template_names(&json).len(), 13, "limit={}: {{json}}", limit);
    }
    let response = server.get("/api/admin/templates?limit=5000&offset=0").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(
        json["limit"].as_i64().unwrap(),
        100,
        "limit ecoado acotado a 100: {{json}}"
    );
    assert_eq!(json["total"].as_i64().unwrap(), 13, "{{json}}");
    assert_eq!(template_names(&json).len(), 13, "{{json}}");
    let response = server.get("/api/admin/templates?offset=-3").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["offset"].as_i64().unwrap(), 0, "{{json}}");
    assert_eq!(json["limit"].as_i64().unwrap(), 20, "{{json}}");
    assert_eq!(json["total"].as_i64().unwrap(), 13, "{{json}}");
    let names = template_names(&json);
    assert_eq!(names.len(), 13, "{{json}}");
    assert_eq!(
        names.first().map(String::as_str),
        Some("404.html"),
        "{{json}}"
    );
}

#[tokio::test]
async fn test_get_template_detail_returns_embedded_source() {
    let (server, _dir, _db) = create_test_server().await;
    let response = server.get("/api/admin/templates/home.html").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["name"].as_str().unwrap(), "home.html");
    assert!(json["source"].as_str().unwrap().contains("site_name"));
    assert_eq!(
        json["source"].as_str().unwrap(),
        json["original_source"].as_str().unwrap()
    );
    assert!(json["current_version"].is_null());
    assert!(!json["is_modified"].as_bool().unwrap_or(false));
}

#[tokio::test]
async fn test_unknown_template_name_is_404_everywhere() {
    let (server, _dir, _db) = create_test_server().await;
    server
        .get("/api/admin/templates/evil.html")
        .await
        .assert_status_not_found();
    server
        .put("/api/admin/templates/evil.html")
        .json(&serde_json::json!({"source": "x"}))
        .await
        .assert_status_not_found();
    server
        .post("/api/admin/templates/evil.html/preview")
        .json(&serde_json::json!({"source": "x"}))
        .await
        .assert_status_not_found();
    server
        .get("/api/admin/templates/evil.html/versions")
        .await
        .assert_status_not_found();
    server
        .post("/api/admin/templates/evil.html/reset")
        .await
        .assert_status_not_found();
    server
        .post("/api/admin/templates/evil.html/versions/1/restore")
        .await
        .assert_status_not_found();
}

#[tokio::test]
async fn test_put_invalid_source_is_400_and_does_not_persist() {
    let (server, _dir, _db) = create_test_server().await;
    let bad_source = "{{ roto";
    let response = server
        .put("/api/admin/templates/home.html")
        .json(&serde_json::json!({"source": bad_source}))
        .await;
    response.assert_status_bad_request();
    let json: serde_json::Value = response.json();
    assert!(
        json["error"]
            .as_str()
            .unwrap_or_default()
            .contains("home.html"),
        "error inesperado: {{json}}"
    );
    let versions = server.get("/api/admin/templates/home.html/versions").await;
    versions.assert_status_ok();
    let vjson: serde_json::Value = versions.json();
    assert_eq!(vjson["items"].as_array().unwrap().len(), 0);
    let detail = server.get("/api/admin/templates/home.html").await;
    detail.assert_status_ok();
    let djson: serde_json::Value = detail.json();
    assert!(djson["current_version"].is_null());
    assert!(!djson["is_modified"].as_bool().unwrap_or(false));
}

#[tokio::test]
async fn test_put_valid_source_publishes_and_applies_to_public_home() {
    let (server, _dir, _db) = create_test_server().await;
    let response = server
        .put("/api/admin/templates/home.html")
        .json(&serde_json::json!({"source": "HOLA {{ site_name }}", "note": "v1"}))
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["version"].as_i64().unwrap(), 1);
    assert_eq!(json["template_name"].as_str().unwrap(), "home.html");
    let detail = server.get("/api/admin/templates/home.html").await;
    let djson: serde_json::Value = detail.json();
    assert_eq!(djson["source"].as_str().unwrap(), "HOLA {{ site_name }}");
    assert_eq!(djson["current_version"].as_i64().unwrap(), 1);
    assert!(djson["is_modified"].as_bool().unwrap_or(false));
    let home = server.get("/").await;
    home.assert_status_ok();
    assert!(home.text().contains("HOLA Mi sitio Skribo"));
}

#[tokio::test]
async fn test_preview_renders_without_persisting() {
    let (server, _dir, _db) = create_test_server().await;
    let response = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({"source": "PREV {{ episode.title }}"}))
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert!(json["html"].as_str().unwrap().contains("PREV"));
    assert!(json["html"].as_str().unwrap().contains("Título de ejemplo"));
    let versions = server
        .get("/api/admin/templates/detail.html/versions")
        .await;
    let vjson: serde_json::Value = versions.json();
    assert_eq!(vjson["items"].as_array().unwrap().len(), 0);
    let detail = server.get("/api/admin/templates/detail.html").await;
    let djson: serde_json::Value = detail.json();
    assert!(djson["current_version"].is_null());
}

#[tokio::test]
async fn test_preview_with_broken_source_is_validation_error_not_500() {
    let (server, _dir, _db) = create_test_server().await;
    let response = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({"source": "{% if %}roto"}))
        .await;
    response.assert_status_bad_request();
}

#[tokio::test]
async fn test_preview_with_real_episode_slug_uses_real_content() {
    let (server, _dir, _db) = create_test_server().await;
    let (series_id, _series_slug) = create_blog_series(&server, "blog-test").await;
    let episode_slug = create_episode(&server, series_id, "hola-real", "Titulo Real").await;
    let response = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({"source": "REAL:{{ episode.title }}", "slug": episode_slug}))
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["html"].as_str().unwrap(), "REAL:Titulo Real");
}

#[tokio::test]
async fn test_preview_with_real_page_slug_uses_real_content() {
    let (server, _dir, _db) = create_test_server().await;
    let page_slug = create_page(&server, "acerca-de", "Acerca de").await;
    let response = server
        .post("/api/admin/templates/page.html/preview")
        .json(&serde_json::json!({"source": "REAL:{{ page.title }}", "slug": page_slug}))
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["html"].as_str().unwrap(), "REAL:Acerca de");
}

#[tokio::test]
async fn test_versions_restore_and_reset_sequence() {
    let (server, _dir, _db) = create_test_server().await;
    for source in ["V1 {{ site_name }}", "V2 {{ site_name }}"] {
        server
            .put("/api/admin/templates/home.html")
            .json(&serde_json::json!({"source": source}))
            .await
            .assert_status_ok();
    }
    let restored = server
        .post("/api/admin/templates/home.html/versions/1/restore")
        .await;
    restored.assert_status_ok();
    let rjson: serde_json::Value = restored.json();
    assert_eq!(rjson["version"].as_i64().unwrap(), 3);
    assert_eq!(rjson["source"].as_str().unwrap(), "V1 {{ site_name }}");
    let reset = server.post("/api/admin/templates/home.html/reset").await;
    reset.assert_status_ok();
    let reset_json: serde_json::Value = reset.json();
    assert_eq!(reset_json["version"].as_i64().unwrap(), 4);
    assert_eq!(reset_json["note"].as_str().unwrap(), "reset al original");
    assert!(reset_json["source"].as_str().unwrap().contains("site_name"));
    let versions = server.get("/api/admin/templates/home.html/versions").await;
    versions.assert_status_ok();
    let vjson: serde_json::Value = versions.json();
    let items = vjson["items"].as_array().unwrap();
    assert_eq!(items.len(), 4);
    let versions_desc: Vec<i64> = items
        .iter()
        .map(|i| i["version"].as_i64().unwrap())
        .collect();
    assert_eq!(versions_desc, vec![4, 3, 2, 1]);
    let detail = server.get("/api/admin/templates/home.html").await;
    let djson: serde_json::Value = detail.json();
    assert_eq!(djson["current_version"].as_i64().unwrap(), 4);
    assert!(!djson["is_modified"].as_bool().unwrap_or(false));
    assert_eq!(
        djson["source"].as_str().unwrap(),
        djson["original_source"].as_str().unwrap()
    );
}

#[tokio::test]
async fn test_restore_unknown_version_is_404() {
    let (server, _dir, _db) = create_test_server().await;
    server
        .post("/api/admin/templates/home.html/versions/99/restore")
        .await
        .assert_status_not_found();
}

#[tokio::test]
async fn test_unknown_name_restore_is_404() {
    let (server, _dir, _db) = create_test_server().await;
    server
        .post("/api/admin/templates/evil.html/versions/1/restore")
        .await
        .assert_status_not_found();
}

#[tokio::test]
async fn test_restore_invalid_historical_source_is_400_and_does_not_publish() {
    let (server, _dir, db) = create_test_server().await;
    let put = server
        .put("/api/admin/templates/detail.html")
        .json(&serde_json::json!({"source": "V1 {{ episode.title }}"}))
        .await;
    put.assert_status_ok();
    let put_json: serde_json::Value = put.json();
    assert_eq!(put_json["version"].as_i64().unwrap(), 1);
    sqlx::query(
        "INSERT INTO template_versions (template_name, version, source, note) 
         VALUES ('detail.html', 2, '{{ roto', 'corrupta')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();
    let restore = server
        .post("/api/admin/templates/detail.html/versions/2/restore")
        .await;
    restore.assert_status_bad_request();
    let err: serde_json::Value = restore.json();
    let msg = err["error"].as_str().unwrap_or_default();
    assert!(msg.contains("detail.html"), "error inesperado: {{err}}");
    assert!(
        msg.contains("v2") || msg.to_lowercase().contains("compila"),
        "error inesperado: {{err}}"
    );
    let versions = server
        .get("/api/admin/templates/detail.html/versions")
        .await;
    versions.assert_status_ok();
    let vjson: serde_json::Value = versions.json();
    let items = vjson["items"].as_array().unwrap();
    assert_eq!(
        items.len(),
        2,
        "no debe publicarse una version nueva: {{vjson}}"
    );
    let versions_desc: Vec<i64> = items
        .iter()
        .map(|i| i["version"].as_i64().unwrap())
        .collect();
    assert_eq!(versions_desc, vec![2, 1]);
    let detail = server.get("/api/admin/templates/detail.html").await;
    let djson: serde_json::Value = detail.json();
    assert_eq!(djson["current_version"].as_i64().unwrap(), 1);
    assert_eq!(djson["source"].as_str().unwrap(), "V1 {{ episode.title }}");
    let (series_id, _series_slug) = create_blog_series(&server, "blog-rt").await;
    let episode_slug = create_episode(&server, series_id, "hola-rt", "Titulo RT").await;
    let preview = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({"source": "V1 {{ episode.title }}", "slug": episode_slug}))
        .await;
    preview.assert_status_ok();
    let pjson: serde_json::Value = preview.json();
    assert_eq!(pjson["html"].as_str().unwrap(), "V1 Titulo RT");
}

#[tokio::test]
async fn test_preview_reflects_candidate_base_when_extending_template() {
    let (server, _dir, _db) = create_test_server().await;
    let new_base = r#"<!DOCTYPE html><html lang="es"><head><meta charset="UTF-8"><title>{{ full_title }}</title></head><body>BASE_MARKER{% block content %}{% endblock %}</body></html>"#;
    let put = server
        .put("/api/admin/templates/base.html")
        .json(&serde_json::json!({"source": new_base}))
        .await;
    put.assert_status_ok();
    let detail_source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/templates/detail.html"
    ))
    .unwrap();
    let preview = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({"source": detail_source}))
        .await;
    preview.assert_status_ok();
    let json: serde_json::Value = preview.json();
    let html = json["html"].as_str().unwrap_or_default();
    assert!(
        html.contains("BASE_MARKER"),
        "debe reflejar base vigente: {{html}}"
    );
    assert!(
        html.contains("Título de ejemplo"),
        "debe renderizar contenido: {{html}}"
    );
}

// Plantillas ad-hoc (#73, custom-templates)

#[tokio::test]
async fn test_create_custom_template_appears_in_list_and_preview_works() {
    let (server, _dir, _db) = create_test_server().await;
    let created = server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "landing.html", "source": "LANDING {{ episode.title }}"}))
        .await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());
    let cjson: serde_json::Value = created.json();
    assert_eq!(cjson["template_name"].as_str().unwrap(), "landing.html");
    assert_eq!(cjson["version"].as_i64().unwrap(), 1);
    assert_eq!(
        cjson["source"].as_str().unwrap(),
        "LANDING {{ episode.title }}"
    );
    let list = server.get("/api/admin/templates").await;
    list.assert_status_ok();
    let ljson: serde_json::Value = list.json();
    let items = ljson["items"].as_array().unwrap();
    assert_eq!(items.len(), 14, "13 embebidas + 1 ad-hoc: {{ljson}}");
    let landing = items
        .iter()
        .find(|i| i["name"].as_str().unwrap() == "landing.html")
        .expect("landing.html en listado");
    assert!(landing["is_custom"].as_bool().unwrap_or(false), "{landing}");
    assert!(
        !landing["is_default"].as_bool().unwrap_or(false),
        "{landing}"
    );
    assert!(
        landing["selectable"].as_bool().unwrap_or(false),
        "{landing}"
    );
    assert!(
        landing["has_override"].as_bool().unwrap_or(false),
        "{landing}"
    );
    assert_eq!(landing["current_version"].as_i64().unwrap(), 1, "{landing}");
    let home = items
        .iter()
        .find(|i| i["name"].as_str().unwrap() == "home.html")
        .unwrap();
    assert!(home["is_default"].as_bool().unwrap_or(false), "{home}");
    assert!(!home["is_custom"].as_bool().unwrap_or(false), "{home}");
    assert!(!home["selectable"].as_bool().unwrap_or(false), "{home}");
    let detail = items
        .iter()
        .find(|i| i["name"].as_str().unwrap() == "detail.html")
        .unwrap();
    assert!(detail["is_default"].as_bool().unwrap_or(false), "{detail}");
    assert!(detail["selectable"].as_bool().unwrap_or(false), "{detail}");
    let det = server.get("/api/admin/templates/landing.html").await;
    det.assert_status_ok();
    let djson: serde_json::Value = det.json();
    assert_eq!(djson["name"].as_str().unwrap(), "landing.html");
    assert_eq!(
        djson["source"].as_str().unwrap(),
        "LANDING {{ episode.title }}"
    );
    assert_eq!(djson["original_source"].as_str().unwrap(), "");
    assert!(!djson["is_default"].as_bool().unwrap_or(false));
    assert!(djson["is_custom"].as_bool().unwrap_or(false));
    assert!(djson["selectable"].as_bool().unwrap_or(false));
    assert_eq!(djson["current_version"].as_i64().unwrap(), 1);
    let preview = server
        .post("/api/admin/templates/landing.html/preview")
        .json(&serde_json::json!({"source": "PREV {{ site_name }}"}))
        .await;
    preview.assert_status_ok();
    let pjson: serde_json::Value = preview.json();
    assert!(pjson["html"].as_str().unwrap().contains("PREV"));
    let put = server
        .put("/api/admin/templates/landing.html")
        .json(&serde_json::json!({"source": "V2 {{ site_name }}"}))
        .await;
    put.assert_status_ok();
    assert_eq!(
        put.json::<serde_json::Value>()["version"].as_i64().unwrap(),
        2
    );
    let versions = server
        .get("/api/admin/templates/landing.html/versions")
        .await;
    versions.assert_status_ok();
    let vjson: serde_json::Value = versions.json();
    assert_eq!(vjson["items"].as_array().unwrap().len(), 2);
    let restored = server
        .post("/api/admin/templates/landing.html/versions/1/restore")
        .await;
    restored.assert_status_ok();
    let rjson: serde_json::Value = restored.json();
    assert_eq!(rjson["version"].as_i64().unwrap(), 3);
    assert_eq!(
        rjson["source"].as_str().unwrap(),
        "LANDING {{ episode.title }}"
    );
}

#[tokio::test]
async fn test_create_custom_template_invalid_name_is_400_and_not_persisted() {
    let (server, _dir, _db) = create_test_server().await;
    let too_long = format!("{}.html", "a".repeat(76));
    for name in [
        "../x.html",
        "Landing.html",
        "bad name.html",
        " landing.html",
        "landing.html ",
        " landing.html ",
        "-x.html",
        "x-.html",
        "x--y.html",
        "x..html",
        "noext",
        "x.htm",
        ".html",
        too_long.as_str(),
    ] {
        let res = server
            .post("/api/admin/templates")
            .json(&serde_json::json!({"name": name, "source": "OK {{ site_name }}"}))
            .await;
        assert_eq!(
            res.status_code(),
            400,
            "nombre {:?} debe ser 400: {}",
            name,
            res.text()
        );
    }
    let list = server.get("/api/admin/templates").await;
    let ljson: serde_json::Value = list.json();
    assert_eq!(ljson["items"].as_array().unwrap().len(), 13);
}

#[tokio::test]
async fn test_create_custom_template_duplicate_embedded_is_409() {
    let (server, _dir, _db) = create_test_server().await;
    let res = server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "home.html", "source": "OK"}))
        .await;
    assert_eq!(res.status_code(), 409, "body: {}", res.text());
    let det = server.get("/api/admin/templates/home.html").await;
    let djson: serde_json::Value = det.json();
    assert!(djson["current_version"].is_null());
    assert!(djson["is_default"].as_bool().unwrap_or(false));
}

#[tokio::test]
async fn test_create_custom_template_duplicate_custom_is_409() {
    let (server, _dir, _db) = create_test_server().await;
    server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "landing.html", "source": "V1 {{ site_name }}"}))
        .await
        .assert_status(axum::http::StatusCode::CREATED);
    let dup = server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "landing.html", "source": "V2 {{ site_name }}"}))
        .await;
    assert_eq!(dup.status_code(), 409, "body: {}", dup.text());
    let det = server.get("/api/admin/templates/landing.html").await;
    let djson: serde_json::Value = det.json();
    assert_eq!(djson["current_version"].as_i64().unwrap(), 1);
    assert_eq!(djson["source"].as_str().unwrap(), "V1 {{ site_name }}");
}

#[tokio::test]
async fn test_create_custom_template_invalid_source_is_400_and_not_persisted() {
    let (server, _dir, _db) = create_test_server().await;
    let bad_source = "{{ roto";
    let res = server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "broken.html", "source": bad_source}))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    server
        .get("/api/admin/templates/broken.html")
        .await
        .assert_status_not_found();
    let list = server.get("/api/admin/templates").await;
    let ljson: serde_json::Value = list.json();
    assert_eq!(ljson["items"].as_array().unwrap().len(), 13);
}

#[tokio::test]
async fn test_delete_custom_template_removes_it_and_preview_404() {
    let (server, _dir, db) = create_test_server().await;
    server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "landing.html", "source": "LANDING {{ episode.title }}"}))
        .await
        .assert_status(axum::http::StatusCode::CREATED);
    let del = server.delete("/api/admin/templates/landing.html").await;
    assert_eq!(del.status_code(), 200, "body: {}", del.text());
    let list = server.get("/api/admin/templates").await;
    let ljson: serde_json::Value = list.json();
    let items = ljson["items"].as_array().unwrap();
    assert_eq!(items.len(), 13);
    assert!(!items
        .iter()
        .any(|i| i["name"].as_str().unwrap() == "landing.html"));
    server
        .get("/api/admin/templates/landing.html")
        .await
        .assert_status_not_found();
    server
        .post("/api/admin/templates/landing.html/preview")
        .json(&serde_json::json!({"source": "x"}))
        .await
        .assert_status_not_found();
    server
        .put("/api/admin/templates/landing.html")
        .json(&serde_json::json!({"source": "x"}))
        .await
        .assert_status_not_found();
    server
        .delete("/api/admin/templates/landing.html")
        .await
        .assert_status_not_found();
    let remaining: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM template_versions WHERE template_name = 'landing.html'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(
        remaining, 0,
        "template_versions debe quedar vacio tras DELETE"
    );
}

#[tokio::test]
async fn test_delete_embedded_template_is_403() {
    let (server, _dir, _db) = create_test_server().await;
    let del = server.delete("/api/admin/templates/detail.html").await;
    assert_eq!(del.status_code(), 403, "body: {}", del.text());
    server
        .get("/api/admin/templates/detail.html")
        .await
        .assert_status_ok();
}

#[tokio::test]
async fn test_reset_custom_template_is_400_and_intact() {
    let (server, _dir, _db) = create_test_server().await;
    server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "landing.html", "source": "LANDING {{ episode.title }}"}))
        .await
        .assert_status(axum::http::StatusCode::CREATED);
    let reset = server.post("/api/admin/templates/landing.html/reset").await;
    assert_eq!(reset.status_code(), 400, "body: {}", reset.text());
    let det = server.get("/api/admin/templates/landing.html").await;
    let djson: serde_json::Value = det.json();
    assert_eq!(
        djson["source"].as_str().unwrap(),
        "LANDING {{ episode.title }}"
    );
    assert_eq!(djson["current_version"].as_i64().unwrap(), 1);
}

#[tokio::test]
async fn test_episode_can_use_custom_template_and_falls_back_after_delete() {
    let (server, _dir, _db) = create_test_server().await;
    server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "landing.html", "source": "LANDING_CUSTOM {{ episode.title }}"}))
        .await
        .assert_status(axum::http::StatusCode::CREATED);
    let (series_id, series_slug) = create_blog_series(&server, "blog-custom").await;
    let url = format!("/api/admin/series/{}/episodes", series_id);
    let created = server
        .post(&url)
        .json(&serde_json::json!({
            "slug": "mi-landing",
            "title": "Mi Landing",
            "content_md": "# Hola

Texto",
            "status": "published",
            "template": "landing.html"
        }))
        .await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());
    let cjson: serde_json::Value = created.json();
    assert_eq!(cjson["template"].as_str().unwrap(), "landing.html");
    let ep_url = format!("/{}/mi-landing/", series_slug);
    let episode = server.get(&ep_url).await;
    episode.assert_status_ok();
    let html = episode.text();
    assert!(html.contains("LANDING_CUSTOM Mi Landing"), "{}", html);
    server
        .delete("/api/admin/templates/landing.html")
        .await
        .assert_status_ok();
    let episode2 = server.get(&ep_url).await;
    episode2.assert_status_ok();
    let html2 = episode2.text();
    assert!(!html2.contains("LANDING_CUSTOM"), "{}", html2);
    assert!(html2.contains("Mi Landing"), "{}", html2);
}

#[tokio::test]
async fn test_episode_with_non_selectable_or_unknown_template_is_rejected() {
    let (server, _dir, _db) = create_test_server().await;
    let (series_id, _series_slug) = create_blog_series(&server, "blog-tpl").await;
    let url = format!("/api/admin/series/{}/episodes", series_id);
    let res = server
        .post(&url)
        .json(&serde_json::json!({
            "slug": "bad-tpl-home",
            "title": "X",
            "content_md": "# X",
            "status": "draft",
            "template": "home.html"
        }))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());
    let res2 = server
        .post(&url)
        .json(&serde_json::json!({
            "slug": "bad-tpl-ghost",
            "title": "X",
            "content_md": "# X",
            "status": "draft",
            "template": "ghost.html"
        }))
        .await;
    assert_eq!(res2.status_code(), 400, "body: {}", res2.text());
}

#[tokio::test]
async fn test_page_can_use_custom_template_and_falls_back_after_delete() {
    let (server, _dir, _db) = create_test_server().await;
    server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "landing.html", "source": "LANDING_CUSTOM {{ page.title }}"}))
        .await
        .assert_status(axum::http::StatusCode::CREATED);
    let created = server
        .post("/api/admin/pages")
        .json(&serde_json::json!({
            "slug": "mi-landing",
            "title": "Mi Landing",
            "content_md": "# Hola

Texto",
            "status": "published",
            "template": "landing.html"
        }))
        .await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());
    let cjson: serde_json::Value = created.json();
    assert_eq!(cjson["template"].as_str().unwrap(), "landing.html");
    let page = server.get("/mi-landing/").await;
    page.assert_status_ok();
    let html = page.text();
    assert!(html.contains("LANDING_CUSTOM Mi Landing"), "{}", html);
    server
        .delete("/api/admin/templates/landing.html")
        .await
        .assert_status_ok();
    let page2 = server.get("/mi-landing/").await;
    page2.assert_status_ok();
    let html2 = page2.text();
    assert!(!html2.contains("LANDING_CUSTOM"), "{}", html2);
    assert!(html2.contains("Mi Landing"), "{}", html2);
}

// Regresiones del code-review (fixpoint, carrera dup, espacios)

/// Una ad-hoc que extiende otra ad-hoc posterior en orden alfabetico
/// (`landing.html` < `layout.html`) debe persistir Y quedar activa:
/// el entorno efectivo se construye en fixpoint multipasada.
#[tokio::test]
async fn test_create_custom_template_extending_later_custom_is_active() {
    let (server, _dir, _db) = create_test_server().await;
    let layout = server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "layout.html", "source": "LAYOUT[{% block content %}{% endblock %}]"}))
        .await;
    assert_eq!(layout.status_code(), 201, "body: {}", layout.text());
    let landing = server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "landing.html", "source": "{% extends \"layout.html\" %}{% block content %}LANDING {{ episode.title }}{% endblock %}"}))
        .await;
    assert_eq!(landing.status_code(), 201, "body: {}", landing.text());
    let list = server.get("/api/admin/templates").await;
    list.assert_status_ok();
    let ljson: serde_json::Value = list.json();
    let items = ljson["items"].as_array().unwrap();
    assert_eq!(
        items.len(),
        15,
        "13 embebidas + layout + landing: {{ljson}}"
    );
    assert!(items
        .iter()
        .any(|i| i["name"].as_str().unwrap() == "layout.html"));
    assert!(items
        .iter()
        .any(|i| i["name"].as_str().unwrap() == "landing.html"));
    let (series_id, series_slug) = create_blog_series(&server, "blog-layout").await;
    let url = format!("/api/admin/series/{}/episodes", series_id);
    let created = server
        .post(&url)
        .json(&serde_json::json!({
            "slug": "landing-layout",
            "title": "Mi Landing Layout",
            "content_md": "# Hola

Texto",
            "status": "published",
            "template": "landing.html"
        }))
        .await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());
    let ep_url = format!("/{}/landing-layout/", series_slug);
    let episode = server.get(&ep_url).await;
    episode.assert_status_ok();
    let html = episode.text();
    assert!(html.contains("LAYOUT["), "layout activo: {}", html);
    assert!(
        html.contains("LANDING Mi Landing Layout"),
        "landing activo: {}",
        html
    );
}

/// Duplicado con source invalida: el 409 manda sobre el 400 de validacion.
#[tokio::test]
async fn test_create_custom_duplicate_with_invalid_source_is_409_not_400() {
    let (server, _dir, _db) = create_test_server().await;
    server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "landing.html", "source": "V1 {{ site_name }}"}))
        .await
        .assert_status(axum::http::StatusCode::CREATED);
    let bad_source = "{{ roto";
    let dup = server
        .post("/api/admin/templates")
        .json(&serde_json::json!({"name": "landing.html", "source": bad_source}))
        .await;
    assert_eq!(dup.status_code(), 409, "body: {}", dup.text());
    let det = server.get("/api/admin/templates/landing.html").await;
    let djson: serde_json::Value = det.json();
    assert_eq!(djson["current_version"].as_i64().unwrap(), 1);
    assert_eq!(djson["source"].as_str().unwrap(), "V1 {{ site_name }}");
}

/// Carrera de duplicado simulada con join!: dos creates concurrentes del
/// mismo nombre (sources validas) -> exactamente un 201 y un 409.
#[tokio::test]
async fn test_create_custom_concurrent_same_name_one_201_one_409() {
    let (server, _dir, _db) = create_test_server().await;
    let (a, b) = tokio::join!(
        server
            .post("/api/admin/templates")
            .json(&serde_json::json!({"name": "carrera.html", "source": "A {{ site_name }}"})),
        server
            .post("/api/admin/templates")
            .json(&serde_json::json!({"name": "carrera.html", "source": "B {{ site_name }}"}))
    );
    let codes = [a.status_code().as_u16(), b.status_code().as_u16()];
    assert!(
        codes.contains(&201) && codes.contains(&409),
        "esperado un 201 y un 409, fueron: {:?}",
        codes
    );
}

// -------------------------------------------------------
// Issue #116 (series-template-cascade): flags selectable /
// selectable_series en list y detail. Fase RED: los flags aún
// no existen en la serialización, estos tests fallarán hasta GREEN.
// -------------------------------------------------------

/// Extrae el item del listado por nombre (busca en todas las páginas).
async fn find_template_item(server: &TestServer, name: &str) -> serde_json::Value {
    let mut offset = 0i64;
    loop {
        let res = server
            .get(&format!("/api/admin/templates?limit=100&offset={offset}"))
            .await;
        assert_eq!(res.status_code(), 200, "list templates: {}", res.text());
        let body: serde_json::Value = res.json();
        if let Some(items) = body["items"].as_array() {
            for item in items {
                if item["name"] == name {
                    return item.clone();
                }
            }
            if (offset + 100) as usize >= body["total"].as_u64().unwrap_or(0) as usize {
                panic!("plantilla {name} no encontrada en el listado");
            }
        } else {
            panic!("respuesta de list sin items: {body}");
        }
        offset += 100;
    }
}

#[tokio::test]
async fn test_list_templates_selectable_flags() {
    let (server, _dir, _db) = create_test_server().await;

    // series.html: no seleccionable como template de post, sí como plantilla de serie.
    let series_item = find_template_item(&server, "series.html").await;
    assert_eq!(
        series_item["selectable"], false,
        "series.html selectable esperado false: {series_item}"
    );
    assert_eq!(
        series_item["selectable_series"], true,
        "series.html selectable_series esperado true: {series_item}"
    );

    // Seleccionables como detalle de post/podcast/show.
    for name in ["post.html", "podcast.html", "show.html", "detail.html"] {
        let item = find_template_item(&server, name).await;
        assert_eq!(
            item["selectable"], true,
            "{name} selectable esperado true: {item}"
        );
        assert_eq!(
            item["selectable_series"], false,
            "{name} selectable_series esperado false: {item}"
        );
    }

    // episode.html: ni una cosa ni otra.
    let ep_item = find_template_item(&server, "episode.html").await;
    assert_eq!(
        ep_item["selectable"], false,
        "episode.html selectable esperado false: {ep_item}"
    );
    assert_eq!(
        ep_item["selectable_series"], false,
        "episode.html selectable_series esperado false: {ep_item}"
    );
}

#[tokio::test]
async fn test_template_detail_selectable_flags() {
    let (server, _dir, _db) = create_test_server().await;

    for (name, selectable, selectable_series) in [
        ("series.html", false, true),
        ("post.html", true, false),
        ("podcast.html", true, false),
        ("show.html", true, false),
        ("detail.html", true, false),
        ("episode.html", false, false),
    ] {
        let res = server.get(&format!("/api/admin/templates/{name}")).await;
        assert_eq!(res.status_code(), 200, "detail {name}: {}", res.text());
        let detail: serde_json::Value = res.json();
        assert_eq!(
            detail["selectable"], selectable,
            "{name} detail selectable esperado {selectable}: {detail}"
        );
        assert_eq!(
            detail["selectable_series"], selectable_series,
            "{name} detail selectable_series esperado {selectable_series}: {detail}"
        );
    }
}

#[tokio::test]
async fn test_custom_template_selectable_flags() {
    let (server, _dir, _db) = create_test_server().await;

    // Plantilla ad-hoc: seleccionable como detalle Y como plantilla de serie.
    let created = server
        .post("/api/admin/templates")
        .json(&serde_json::json!({
            "name": "mi-custom.html",
            "source": "<h1>{{ post_title }}</h1>",
        }))
        .await;
    assert!(
        created.status_code().is_success(),
        "create custom template: {}",
        created.text()
    );

    let item = find_template_item(&server, "mi-custom.html").await;
    assert_eq!(
        item["selectable"], true,
        "custom selectable esperado true: {item}"
    );
    assert_eq!(
        item["selectable_series"], true,
        "custom selectable_series esperado true: {item}"
    );

    let detail = server.get("/api/admin/templates/mi-custom.html").await;
    assert_eq!(
        detail.status_code(),
        200,
        "detail custom: {}",
        detail.text()
    );
    let detail: serde_json::Value = detail.json();
    assert_eq!(
        detail["selectable"], true,
        "custom detail selectable esperado true: {detail}"
    );
    assert_eq!(
        detail["selectable_series"], true,
        "custom detail selectable_series esperado true: {detail}"
    );
}
