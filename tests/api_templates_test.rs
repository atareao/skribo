//! Tests de integración para la API admin de plantillas.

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

#[tokio::test]
async fn test_list_templates_returns_twelve_embedded_without_override() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.get("/api/admin/templates").await;
    response.assert_status_ok();

    let json: serde_json::Value = response.json();
    let items = json["items"].as_array().unwrap();
    assert_eq!(items.len(), 13);
    for item in items {
        assert_eq!(item["has_override"], false, "{item}");
        assert!(item["current_version"].is_null(), "{item}");
        assert!(item["name"].as_str().unwrap().ends_with(".html"));
    }
    assert!(items.iter().any(|i| i["name"] == "base.html"));
    assert!(items.iter().any(|i| i["name"] == "detail.html"));
    assert!(items.iter().any(|i| i["name"] == "series.html"));
    assert!(items.iter().any(|i| i["name"] == "episode.html"));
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
async fn test_list_templates_pagination_defaults_return_all_and_total() {
    let (server, _dir, _db) = create_test_server().await;

    // Sin params: limit efectivo 20 y offset 0; el conjunto (13 embebidas)
    // cabe entero y `total` lo refleja, ordenado por name ASC.
    let response = server.get("/api/admin/templates").await;
    response.assert_status_ok();

    let json: serde_json::Value = response.json();
    assert_eq!(json["total"], 13, "{json}");
    assert_eq!(json["limit"], 20, "{json}");
    assert_eq!(json["offset"], 0, "{json}");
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
    assert_eq!(first_json["total"], 13, "{first_json}");
    assert_eq!(first_json["limit"], 2, "{first_json}");
    assert_eq!(first_json["offset"], 0, "{first_json}");
    let first_names = template_names(&first_json);
    assert_eq!(first_names.len(), 2, "{first_json}");

    let second = server.get("/api/admin/templates?limit=2&offset=2").await;
    second.assert_status_ok();
    let second_json: serde_json::Value = second.json();
    assert_eq!(second_json["total"], 13, "{second_json}");
    assert_eq!(second_json["limit"], 2, "{second_json}");
    assert_eq!(second_json["offset"], 2, "{second_json}");
    let second_names = template_names(&second_json);
    assert_eq!(second_names.len(), 2, "{second_json}");
    assert!(
        second_names.iter().all(|n| !first_names.contains(n)),
        "páginas disjuntas: {first_names:?} vs {second_names:?}"
    );

    // Recorrer el resto de páginas: la unión es el total, sin duplicados,
    // y coincide con el listado completo sin paginar.
    // Con 13 templates y limit=2: offsets 0,2,4,6,8,10,12 = 7 páginas (la última tiene 1 item)
    let mut all = first_names;
    all.extend(second_names);
    for offset in [4, 6, 8, 10, 12] {
        let page = server
            .get(&format!("/api/admin/templates?limit=2&offset={offset}"))
            .await;
        page.assert_status_ok();
        let page_json: serde_json::Value = page.json();
        assert_eq!(page_json["total"], 13, "{page_json}");
        let page_names = template_names(&page_json);
        // La última página (offset=12) tiene 1 item, las demás 2
        let expected_len = if offset == 12 { 1 } else { 2 };
        assert_eq!(page_names.len(), expected_len, "{page_json}");
        assert!(
            page_names.iter().all(|n| !all.contains(n)),
            "página offset={offset} disjunta: {page_names:?} vs {all:?}"
        );
        all.extend(page_names);
    }
    assert_eq!(all.len(), 13, "las páginas suman el total: {all:?}");

    let full = server.get("/api/admin/templates").await;
    full.assert_status_ok();
    let full_json: serde_json::Value = full.json();
    assert_eq!(all, template_names(&full_json));
}

#[tokio::test]
async fn test_list_templates_pagination_clamps_anomalous_values() {
    let (server, _dir, _db) = create_test_server().await;

    // Contrato (mismo que list_posts): limit <= 0 → 20 efectivo en el eco.
    for limit in ["0", "-5"] {
        let response = server
            .get(&format!("/api/admin/templates?limit={limit}"))
            .await;
        response.assert_status_ok();
        let json: serde_json::Value = response.json();
        assert_eq!(json["limit"], 20, "limit={limit}: {json}");
        assert_eq!(json["offset"], 0, "limit={limit}: {json}");
        assert_eq!(json["total"], 13, "limit={limit}: {json}");
        assert_eq!(template_names(&json).len(), 13, "limit={limit}: {json}");
    }

    // limit enorme: ecoado acotado a 100 (máximo del espejo CSS), no 5000.
    let response = server.get("/api/admin/templates?limit=5000&offset=0").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["limit"], 100, "limit ecoado acotado a 100: {json}");
    assert_eq!(json["total"], 13, "{json}");
    assert_eq!(template_names(&json).len(), 13, "{json}");

    // offset negativo → 0 efectivo en el eco, primera página.
    let response = server.get("/api/admin/templates?offset=-3").await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["offset"], 0, "{json}");
    assert_eq!(json["limit"], 20, "{json}");
    assert_eq!(json["total"], 13, "{json}");
    let names = template_names(&json);
    assert_eq!(names.len(), 13, "{json}");
    assert_eq!(
        names.first().map(String::as_str),
        Some("404.html"),
        "{json}"
    );
}

#[tokio::test]
async fn test_get_template_detail_returns_embedded_source() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server.get("/api/admin/templates/home.html").await;
    response.assert_status_ok();

    let json: serde_json::Value = response.json();
    assert_eq!(json["name"], "home.html");
    assert!(json["source"].as_str().unwrap().contains("site_name"));
    assert_eq!(json["source"], json["original_source"]);
    assert!(json["current_version"].is_null());
    assert_eq!(json["is_modified"], false);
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
        .json(&serde_json::json!({ "source": "x" }))
        .await
        .assert_status_not_found();
    server
        .post("/api/admin/templates/evil.html/preview")
        .json(&serde_json::json!({ "source": "x" }))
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

    let response = server
        .put("/api/admin/templates/home.html")
        .json(&serde_json::json!({ "source": "{{ roto" }))
        .await;
    response.assert_status_bad_request();
    let json: serde_json::Value = response.json();
    assert!(
        json["error"]
            .as_str()
            .unwrap_or_default()
            .contains("home.html"),
        "error inesperado: {json}"
    );

    // Sin nueva versión y detalle intacto (sigue el embebido).
    let versions = server.get("/api/admin/templates/home.html/versions").await;
    versions.assert_status_ok();
    let vjson: serde_json::Value = versions.json();
    assert_eq!(vjson["items"].as_array().unwrap().len(), 0);

    let detail = server.get("/api/admin/templates/home.html").await;
    detail.assert_status_ok();
    let djson: serde_json::Value = detail.json();
    assert!(djson["current_version"].is_null());
    assert_eq!(djson["is_modified"], false);
}

#[tokio::test]
async fn test_put_valid_source_publishes_and_applies_to_public_home() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .put("/api/admin/templates/home.html")
        .json(&serde_json::json!({ "source": "HOLA {{ site_name }}", "note": "v1" }))
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["version"], 1);
    assert_eq!(json["template_name"], "home.html");

    let detail = server.get("/api/admin/templates/home.html").await;
    let djson: serde_json::Value = detail.json();
    assert_eq!(djson["source"], "HOLA {{ site_name }}");
    assert_eq!(djson["current_version"], 1);
    assert_eq!(djson["is_modified"], true);

    // El render público usa el override sin reiniciar.
    let home = server.get("/").await;
    home.assert_status_ok();
    assert!(home.text().contains("HOLA Mi sitio Skribo"));
}

#[tokio::test]
async fn test_preview_renders_without_persisting() {
    let (server, _dir, _db) = create_test_server().await;

    let response = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({ "source": "PREV {{ post.title }}" }))
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert!(json["html"].as_str().unwrap().contains("PREV"));
    assert!(json["html"].as_str().unwrap().contains("Título de ejemplo"));

    // Nada persistido y render público intacto.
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
        .json(&serde_json::json!({ "source": "{% if %}roto" }))
        .await;
    response.assert_status_bad_request();
}

#[tokio::test]
async fn test_preview_with_real_slug_uses_real_content() {
    let (server, _dir, db) = create_test_server().await;

    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at) \
         VALUES ('post-real-1', 'hola-real', 'post', 'Titulo Real', 'Resumen', '# Hola', '<p>Real</p>', 'published', 'public', datetime('now'))",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    let response = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({ "source": "REAL:{{ post.title }}", "slug": "hola-real" }))
        .await;
    response.assert_status_ok();
    let json: serde_json::Value = response.json();
    assert_eq!(json["html"], "REAL:Titulo Real");
}

#[tokio::test]
async fn test_versions_restore_and_reset_sequence() {
    let (server, _dir, _db) = create_test_server().await;

    for source in ["V1 {{ site_name }}", "V2 {{ site_name }}"] {
        server
            .put("/api/admin/templates/home.html")
            .json(&serde_json::json!({ "source": source }))
            .await
            .assert_status_ok();
    }

    // Restore v1 -> nueva versión 3 con el source de v1.
    let restored = server
        .post("/api/admin/templates/home.html/versions/1/restore")
        .await;
    restored.assert_status_ok();
    let rjson: serde_json::Value = restored.json();
    assert_eq!(rjson["version"], 3);
    assert_eq!(rjson["source"], "V1 {{ site_name }}");

    // Reset -> versión 4 con el embebido y nota «reset al original».
    let reset = server.post("/api/admin/templates/home.html/reset").await;
    reset.assert_status_ok();
    let reset_json: serde_json::Value = reset.json();
    assert_eq!(reset_json["version"], 4);
    assert_eq!(reset_json["note"], "reset al original");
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
    assert_eq!(djson["current_version"], 4);
    assert_eq!(djson["is_modified"], false);
    assert_eq!(djson["source"], djson["original_source"]);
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

    // v1 válida publicada por API (queda vigente).
    let put = server
        .put("/api/admin/templates/detail.html")
        .json(&serde_json::json!({ "source": "V1 {{ post.title }}" }))
        .await;
    put.assert_status_ok();
    let put_json: serde_json::Value = put.json();
    assert_eq!(put_json["version"], 1);

    // Inyecta una versión v2 histórica CORRUPTA directamente en BD (sin pasar
    // por la API ni marcarla vigente). Simula un source histórico que no compila
    // contra el entorno candidato actual.
    sqlx::query(
        "INSERT INTO template_versions (template_name, version, source, note) \
         VALUES ('detail.html', 2, '{{ roto', 'corrupta')",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();

    // Restaurar v2 debe fallar con 400 (validación previa) y NO publicar v3.
    let restore = server
        .post("/api/admin/templates/detail.html/versions/2/restore")
        .await;
    restore.assert_status_bad_request();
    let err: serde_json::Value = restore.json();
    let msg = err["error"].as_str().unwrap_or_default();
    assert!(msg.contains("detail.html"), "error inesperado: {err}");
    assert!(
        msg.contains("v2") || msg.to_lowercase().contains("compila"),
        "error inesperado: {err}"
    );

    // DB intacta: no se creó v3, siguen 2 versiones (v1 válida + v2 corrupta inyectada).
    let versions = server
        .get("/api/admin/templates/detail.html/versions")
        .await;
    versions.assert_status_ok();
    let vjson: serde_json::Value = versions.json();
    let items = vjson["items"].as_array().unwrap();
    assert_eq!(
        items.len(),
        2,
        "no debe publicarse una versión nueva: {vjson}"
    );
    let versions_desc: Vec<i64> = items
        .iter()
        .map(|i| i["version"].as_i64().unwrap())
        .collect();
    assert_eq!(versions_desc, vec![2, 1]);

    // Vigente intacto: sigue siendo v1.
    let detail = server.get("/api/admin/templates/detail.html").await;
    let djson: serde_json::Value = detail.json();
    assert_eq!(djson["current_version"], 1);
    assert_eq!(djson["source"], "V1 {{ post.title }}");

    // Runtime intacto: el público sigue renderizando con v1 (no fallback embebido).
    // Usamos preview con slug real para observar el render efectivo de detail.html.
    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, published_at) \
         VALUES ('post-rt-1', 'hola-rt', 'post', 'Titulo RT', 'Resumen', '# Hola', '<p>RT</p>', 'published', 'public', datetime('now'))",
    )
    .execute(&db.write_pool)
    .await
    .unwrap();
    let preview = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({ "source": "V1 {{ post.title }}", "slug": "hola-rt" }))
        .await;
    preview.assert_status_ok();
    let pjson: serde_json::Value = preview.json();
    assert_eq!(pjson["html"], "V1 Titulo RT");
}

#[tokio::test]
async fn test_preview_reflects_candidate_base_when_extending_template() {
    let (server, _dir, _db) = create_test_server().await;

    // Publica una base.html válida con un marcador. La validación usa el entorno
    // candidato completo (embebidos + overrides vigentes), así que es aceptada.
    let new_base = r#"<!DOCTYPE html><html lang="es"><head><meta charset="UTF-8"><title>{{ full_title }}</title></head><body>BASE_MARKER{% block content %}{% endblock %}</body></html>"#;
    let put = server
        .put("/api/admin/templates/base.html")
        .json(&serde_json::json!({ "source": new_base }))
        .await;
    put.assert_status_ok();

    // Previsualizar detail.html (que extiende base.html) con su source original
    // debe reflejar el override vigente de base.html (entorno candidato completo).
    let detail_source = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/templates/detail.html"
    ))
    .unwrap();
    let preview = server
        .post("/api/admin/templates/detail.html/preview")
        .json(&serde_json::json!({ "source": detail_source }))
        .await;
    preview.assert_status_ok();
    let json: serde_json::Value = preview.json();
    let html = json["html"].as_str().unwrap_or_default();
    assert!(
        html.contains("BASE_MARKER"),
        "debe reflejar base vigente: {html}"
    );
    assert!(
        html.contains("Título de ejemplo"),
        "debe renderizar contenido: {html}"
    );
}

// ── Plantillas ad-hoc (#73, custom-templates) ─────────────────────────────

async fn create_custom(server: &TestServer, name: &str, source: &str) -> axum_test::TestResponse {
    server
        .post("/api/admin/templates")
        .json(&serde_json::json!({ "name": name, "source": source }))
        .await
}

#[tokio::test]
async fn test_create_custom_template_appears_in_list_and_preview_works() {
    let (server, _dir, _db) = create_test_server().await;

    let created = create_custom(&server, "landing.html", "LANDING {{ site_name }}").await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());
    let cjson: serde_json::Value = created.json();
    assert_eq!(cjson["template_name"], "landing.html");
    assert_eq!(cjson["version"], 1);
    assert_eq!(cjson["source"], "LANDING {{ site_name }}");

    // Listado: la ad-hoc aparece marcada; las embebidas llevan is_default.
    let list = server.get("/api/admin/templates").await;
    list.assert_status_ok();
    let ljson: serde_json::Value = list.json();
    let items = ljson["items"].as_array().unwrap();
    assert_eq!(items.len(), 14, "13 embebidas + 1 ad-hoc: {ljson}");
    let landing = items
        .iter()
        .find(|i| i["name"] == "landing.html")
        .expect("landing.html en listado");
    assert_eq!(landing["is_custom"], true, "{landing}");
    assert_eq!(landing["is_default"], false, "{landing}");
    assert_eq!(landing["selectable"], true, "{landing}");
    assert_eq!(landing["has_override"], true, "{landing}");
    assert_eq!(landing["current_version"], 1, "{landing}");
    let home = items.iter().find(|i| i["name"] == "home.html").unwrap();
    assert_eq!(home["is_default"], true, "{home}");
    assert_eq!(home["is_custom"], false, "{home}");
    assert_eq!(home["selectable"], false, "{home}");
    let detail = items.iter().find(|i| i["name"] == "detail.html").unwrap();
    assert_eq!(detail["is_default"], true, "{detail}");
    assert_eq!(detail["selectable"], true, "{detail}");

    // Detalle de la ad-hoc.
    let det = server.get("/api/admin/templates/landing.html").await;
    det.assert_status_ok();
    let djson: serde_json::Value = det.json();
    assert_eq!(djson["name"], "landing.html");
    assert_eq!(djson["source"], "LANDING {{ site_name }}");
    assert_eq!(djson["original_source"], "");
    assert_eq!(djson["is_default"], false);
    assert_eq!(djson["is_custom"], true);
    assert_eq!(djson["selectable"], true);
    assert_eq!(djson["current_version"], 1);

    // Preview funciona sin persistir.
    let preview = server
        .post("/api/admin/templates/landing.html/preview")
        .json(&serde_json::json!({ "source": "PREV {{ site_name }}" }))
        .await;
    preview.assert_status_ok();
    let pjson: serde_json::Value = preview.json();
    assert!(pjson["html"].as_str().unwrap().contains("PREV"));

    // PUT sobre la ad-hoc existente publica v2; historial y restore operan.
    let put = server
        .put("/api/admin/templates/landing.html")
        .json(&serde_json::json!({ "source": "V2 {{ site_name }}" }))
        .await;
    put.assert_status_ok();
    assert_eq!(put.json::<serde_json::Value>()["version"], 2);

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
    assert_eq!(rjson["version"], 3);
    assert_eq!(rjson["source"], "LANDING {{ site_name }}");
}

#[tokio::test]
async fn test_create_custom_template_invalid_name_is_400_and_not_persisted() {
    let (server, _dir, _db) = create_test_server().await;

    let too_long = format!("{}.html", "a".repeat(76)); // 81 chars > 80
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
        let res = create_custom(&server, name, "OK {{ site_name }}").await;
        assert_eq!(
            res.status_code(),
            400,
            "nombre {name:?} debe ser 400: {}",
            res.text()
        );
    }

    // Nada quedó persistido: el listado sigue con las 13 embebidas.
    let list = server.get("/api/admin/templates").await;
    let ljson: serde_json::Value = list.json();
    assert_eq!(ljson["items"].as_array().unwrap().len(), 13);
}

#[tokio::test]
async fn test_create_custom_template_duplicate_embedded_is_409() {
    let (server, _dir, _db) = create_test_server().await;
    let res = create_custom(&server, "home.html", "OK").await;
    assert_eq!(res.status_code(), 409, "body: {}", res.text());
    // home.html sigue siendo la embebida sin override.
    let det = server.get("/api/admin/templates/home.html").await;
    let djson: serde_json::Value = det.json();
    assert!(djson["current_version"].is_null());
    assert_eq!(djson["is_default"], true);
}

#[tokio::test]
async fn test_create_custom_template_duplicate_custom_is_409() {
    let (server, _dir, _db) = create_test_server().await;
    create_custom(&server, "landing.html", "V1 {{ site_name }}")
        .await
        .assert_status(axum::http::StatusCode::CREATED);
    let dup = create_custom(&server, "landing.html", "V2 {{ site_name }}").await;
    assert_eq!(dup.status_code(), 409, "body: {}", dup.text());
    // La vigente sigue siendo v1.
    let det = server.get("/api/admin/templates/landing.html").await;
    let djson: serde_json::Value = det.json();
    assert_eq!(djson["current_version"], 1);
    assert_eq!(djson["source"], "V1 {{ site_name }}");
}

#[tokio::test]
async fn test_create_custom_template_invalid_source_is_400_and_not_persisted() {
    let (server, _dir, _db) = create_test_server().await;
    let res = create_custom(&server, "broken.html", "{{ roto").await;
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
    create_custom(&server, "landing.html", "LANDING {{ site_name }}")
        .await
        .assert_status(axum::http::StatusCode::CREATED);

    let del = server.delete("/api/admin/templates/landing.html").await;
    assert_eq!(del.status_code(), 200, "body: {}", del.text());

    // Desaparece del listado, del detalle y del preview/PUT.
    let list = server.get("/api/admin/templates").await;
    let ljson: serde_json::Value = list.json();
    let items = ljson["items"].as_array().unwrap();
    assert_eq!(items.len(), 13);
    assert!(!items.iter().any(|i| i["name"] == "landing.html"));

    server
        .get("/api/admin/templates/landing.html")
        .await
        .assert_status_not_found();
    server
        .post("/api/admin/templates/landing.html/preview")
        .json(&serde_json::json!({ "source": "x" }))
        .await
        .assert_status_not_found();
    server
        .put("/api/admin/templates/landing.html")
        .json(&serde_json::json!({ "source": "x" }))
        .await
        .assert_status_not_found();
    // Segundo DELETE: ya no existe → 404.
    server
        .delete("/api/admin/templates/landing.html")
        .await
        .assert_status_not_found();

    // BD limpia: no quedan versiones huérfanas de la ad-hoc borrada.
    let remaining: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM template_versions WHERE template_name = 'landing.html'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(
        remaining, 0,
        "template_versions debe quedar vacío tras DELETE"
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
    create_custom(&server, "landing.html", "LANDING {{ site_name }}")
        .await
        .assert_status(axum::http::StatusCode::CREATED);

    let reset = server.post("/api/admin/templates/landing.html/reset").await;
    assert_eq!(reset.status_code(), 400, "body: {}", reset.text());

    let det = server.get("/api/admin/templates/landing.html").await;
    let djson: serde_json::Value = det.json();
    assert_eq!(djson["source"], "LANDING {{ site_name }}");
    assert_eq!(djson["current_version"], 1);
}

#[tokio::test]
async fn test_post_can_use_custom_template_and_falls_back_after_delete() {
    let (server, _dir, _db) = create_test_server().await;

    create_custom(&server, "landing.html", "LANDING_CUSTOM {{ post.title }}")
        .await
        .assert_status(axum::http::StatusCode::CREATED);

    // Un page publicado con template_name ad-hoc se crea vía API admin.
    let created = server
        .post("/api/admin/posts")
        .json(&serde_json::json!({
            "slug": "mi-landing",
            "post_type": "page",
            "title": "Mi Landing",
            "summary": "Resumen",
            "content_md": "# Hola\n\nTexto",
            "status": "published",
            "visibility": "public",
            "template_name": "landing.html"
        }))
        .await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());
    let cjson: serde_json::Value = created.json();
    assert_eq!(cjson["template_name"], "landing.html");

    // El render público usa la ad-hoc.
    let page = server.get("/page/mi-landing/").await;
    page.assert_status_ok();
    let html = page.text();
    assert!(html.contains("LANDING_CUSTOM Mi Landing"), "{html}");

    // Al borrar la ad-hoc, el render cae a detail.html (fallback existente).
    server
        .delete("/api/admin/templates/landing.html")
        .await
        .assert_status_ok();
    let page2 = server.get("/page/mi-landing/").await;
    page2.assert_status_ok();
    let html2 = page2.text();
    assert!(!html2.contains("LANDING_CUSTOM"), "{html2}");
    assert!(html2.contains("Mi Landing"), "{html2}");
}

#[tokio::test]
async fn test_post_with_non_selectable_or_unknown_template_is_rejected() {
    let (server, _dir, _db) = create_test_server().await;

    // home.html es embebida pero NO de detalle: 400.
    let res = server
        .post("/api/admin/posts")
        .json(&serde_json::json!({
            "slug": "bad-tpl-home",
            "post_type": "page",
            "title": "X",
            "content_md": "# X",
            "status": "draft",
            "visibility": "public",
            "template_name": "home.html"
        }))
        .await;
    assert_eq!(res.status_code(), 400, "body: {}", res.text());

    // Nombre inexistente (ni embebido de detalle ni ad-hoc): 400.
    let res2 = server
        .post("/api/admin/posts")
        .json(&serde_json::json!({
            "slug": "bad-tpl-ghost",
            "post_type": "post",
            "title": "X",
            "content_md": "# X",
            "status": "draft",
            "visibility": "public",
            "template_name": "ghost.html"
        }))
        .await;
    assert_eq!(res2.status_code(), 400, "body: {}", res2.text());
}

// ── Regresiones del code-review (fixpoint, carrera dup, espacios) ─────────

/// Una ad-hoc que extiende otra ad-hoc posterior en orden alfabético
/// (`landing.html` < `layout.html`) debe persistir Y quedar activa:
/// el entorno efectivo se construye en fixpoint multipasada. Antes la
/// pasada única descartaba la dependiente en reload y el POST devolvía
/// 409 tras persistir (divergencia BD/runtime).
#[tokio::test]
async fn test_create_custom_template_extending_later_custom_is_active() {
    let (server, _dir, _db) = create_test_server().await;

    let layout = create_custom(
        &server,
        "layout.html",
        "LAYOUT[{% block content %}{% endblock %}]",
    )
    .await;
    assert_eq!(layout.status_code(), 201, "body: {}", layout.text());

    let landing = create_custom(
        &server,
        "landing.html",
        "{% extends \"layout.html\" %}{% block content %}LANDING {{ post.title }}{% endblock %}",
    )
    .await;
    assert_eq!(landing.status_code(), 201, "body: {}", landing.text());

    // Ambas activas en el listado/detalle.
    let list = server.get("/api/admin/templates").await;
    list.assert_status_ok();
    let ljson: serde_json::Value = list.json();
    let items = ljson["items"].as_array().unwrap();
    assert_eq!(items.len(), 15, "13 embebidas + layout + landing: {ljson}");
    assert!(items.iter().any(|i| i["name"] == "layout.html"));
    assert!(items.iter().any(|i| i["name"] == "landing.html"));

    // Render público con ambas: la página usa landing.html que extiende
    // layout.html; si alguna quedó fuera del entorno, fallaría a detail.html.
    let created = server
        .post("/api/admin/posts")
        .json(&serde_json::json!({
            "slug": "landing-layout",
            "post_type": "page",
            "title": "Mi Landing Layout",
            "summary": "Resumen",
            "content_md": "# Hola\n\nTexto",
            "status": "published",
            "visibility": "public",
            "template_name": "landing.html"
        }))
        .await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());

    let page = server.get("/page/landing-layout/").await;
    page.assert_status_ok();
    let html = page.text();
    assert!(html.contains("LAYOUT["), "layout activo: {html}");
    assert!(
        html.contains("LANDING Mi Landing Layout"),
        "landing activo: {html}"
    );
}

/// Duplicado con source inválida: el 409 manda sobre el 400 de validación
/// (re-chequeo dentro del lock, antes de validate_candidate).
#[tokio::test]
async fn test_create_custom_duplicate_with_invalid_source_is_409_not_400() {
    let (server, _dir, _db) = create_test_server().await;

    create_custom(&server, "landing.html", "V1 {{ site_name }}")
        .await
        .assert_status(axum::http::StatusCode::CREATED);

    let dup = create_custom(&server, "landing.html", "{{ roto").await;
    assert_eq!(dup.status_code(), 409, "body: {}", dup.text());

    // La vigente sigue siendo v1 sin tocar.
    let det = server.get("/api/admin/templates/landing.html").await;
    let djson: serde_json::Value = det.json();
    assert_eq!(djson["current_version"], 1);
    assert_eq!(djson["source"], "V1 {{ site_name }}");
}

/// Carrera de duplicado simulada con join!: dos creates concurrentes del
/// mismo nombre (sources válidas) → exactamente un 201 y un 409.
#[tokio::test]
async fn test_create_custom_concurrent_same_name_one_201_one_409() {
    let (server, _dir, _db) = create_test_server().await;

    let (a, b) = tokio::join!(
        create_custom(&server, "carrera.html", "A {{ site_name }}"),
        create_custom(&server, "carrera.html", "B {{ site_name }}"),
    );
    let codes = [a.status_code().as_u16(), b.status_code().as_u16()];
    assert!(
        codes.contains(&201) && codes.contains(&409),
        "esperado un 201 y un 409, fueron: {codes:?}"
    );
}
