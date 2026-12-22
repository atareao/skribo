#! Admin API tests for episode state transitions and edit semantics.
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
    let dir = Arc::new(tempfile::TempDir::new().unwrap());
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

// Helper: meta para podcast (con audio)
fn podcast_meta() -> serde_json::Value {
    json!({"audio":{"url":"https://example.com/a.mp3","mime_type":"audio/mpeg","bytes":1,"duration_seconds":10}})
}

// T1.1: published_at roundtrip
#[tokio::test]
async fn admin_api_episodes_edit_published_at_roundtrip() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-t1","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201, "create series: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Draft ep t1","content_md":"hola","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201, "create episode: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server.put(&format!("/api/admin/episodes/{ep_id}")).json(&json!({"title":"Updated ep t1","status":"published","published_at":"2026-06-15T14:30:00Z"})).await;
    assert_eq!(
        res.status_code(),
        200,
        "update con published_at valido: {}",
        res.text()
    );
    let updated: serde_json::Value = res.json();
    assert_eq!(
        updated["published_at"].as_str(),
        Some("2026-06-15T14:30:00Z"),
        "published_at debe persistirse en la respuesta"
    );

    let get_res = server.get(&format!("/api/admin/episodes/{ep_id}")).await;
    assert_eq!(
        get_res.status_code(),
        200,
        "get episode after update: {}",
        get_res.text()
    );
    let got: serde_json::Value = get_res.json();
    assert!(
        got["published_at"].is_string(),
        "published_at debe aparecer en GET, got: {}",
        got
    );
}

// T1.1b: formato de fecha inválido -> 400.
#[tokio::test]
async fn admin_api_episodes_edit_invalid_published_at_format() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-t1b","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201, "create series: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Draft ep t1b","content_md":"hola","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201, "create episode: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title":"Updated ep t1b","status":"published","published_at":"no-es-fecha"}))
        .await;
    assert_eq!(
        res.status_code().as_u16(),
        400,
        "formato de fecha invalido debe dar 400, got {}: {}",
        res.status_code(),
        res.text()
    );
}

// T1.2: PUT mueve series_id a una serie existente (mismo tipo, sin meta requerida).
#[tokio::test]
async fn admin_api_episodes_edit_move_series_id() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s1 = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-t2-orig","title":"Blog Orig","type":"post"}))
        .await;
    assert_eq!(s1.status_code(), 201, "create series: {}", s1.text());
    let series1: serde_json::Value = s1.json();
    let series1_id = series1["id"].as_i64().unwrap();

    let s2 = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-t2-dest","title":"Blog Dest","type":"post"}))
        .await;
    assert_eq!(s2.status_code(), 201, "create series: {}", s2.text());
    let series2: serde_json::Value = s2.json();
    let series2_id = series2["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series1_id}/episodes"))
        .json(&json!({"title":"Ep to move","content_md":"x","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201, "create episode: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title":"Ep movido","series_id": series2_id,"status":"published"}))
        .await;
    assert_eq!(
        res.status_code(),
        200,
        "mover series_id mismo tipo debe dar 200, got {}: {}",
        res.status_code(),
        res.text()
    );

    let get_res = server.get(&format!("/api/admin/episodes/{ep_id}")).await;
    assert_eq!(
        get_res.status_code(),
        200,
        "get episode after move: {}",
        get_res.text()
    );
    let got: serde_json::Value = get_res.json();
    assert_eq!(
        got["series_id"].as_i64(),
        Some(series2_id),
        "episodio debe quedar en serie destino, got series_id={}",
        got["series_id"]
    );
    assert_eq!(
        got["title"], "Ep movido",
        "titulo debe ser Ep movido, got: {}",
        got["title"]
    );
}

// T1.2b: serie destino inexistente -> 404.
#[tokio::test]
async fn admin_api_episodes_edit_series_destination_not_found() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-t2b","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Ep for series move","content_md":"x","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201);
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title":"Ep a serie inexistente","series_id": 9999,"status":"published"}))
        .await;
    assert_eq!(
        res.status_code().as_u16(),
        404,
        "serie destino inexistente debe dar 404, got {}: {}",
        res.status_code(),
        res.text()
    );
}

// T1.2c: colisión de slug en serie destino -> 409.
#[tokio::test]
async fn admin_api_episodes_edit_series_collision() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-t2c","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();

    let e1 = server
        .post(&format!("/api/admin/series/{}/episodes", series["id"]))
        .json(&json!({"title":"Ep1","slug":"ep-one","content_md":"x","status":"draft"}))
        .await;
    assert_eq!(e1.status_code(), 201, "crear ep1: {}", e1.text());
    let e2 = server
        .post(&format!("/api/admin/series/{}/episodes", series["id"]))
        .json(&json!({"title":"Ep2","slug":"ep-two","content_md":"y","status":"draft"}))
        .await;
    assert_eq!(e2.status_code(), 201, "crear ep2: {}", e2.text());
    let ep2: serde_json::Value = e2.json();

    let res = server
        .put(&format!("/api/admin/episodes/{}", ep2["id"]))
        .json(&json!({"title":"Ep renombrado","slug":"ep-one"}))
        .await;
    assert_eq!(
        res.status_code().as_u16(),
        409,
        "colisión de slug debe dar 409, got {}: {}",
        res.status_code(),
        res.text()
    );
}

// T1.2d: meta revalidada contra el tipo de la serie destino -> 400 cuando no aplica.
#[tokio::test]
async fn admin_api_episodes_edit_meta_revalidation() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"pod-t2d","title":"Podcast","type":"podcast"}))
        .await;
    assert_eq!(s.status_code(), 201, "crear serie podcast: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server.post(&format!("/api/admin/series/{series_id}/episodes")).json(&json!({"title":"Ep con audio","content_md":"x","status":"draft","meta": podcast_meta()})).await;
    assert_eq!(e.status_code(), 201, "crear episodio podcast: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let s2 = server
        .post("/api/admin/series")
        .json(&json!({"slug":"show-t2d","title":"Show","type":"show"}))
        .await;
    assert_eq!(s2.status_code(), 201, "crear serie show: {}", s2.text());
    let series2: serde_json::Value = s2.json();
    let series2_id = series2["id"].as_i64().unwrap();

    // Mover el episodio a la serie show sin meta de video -> 400 (regla aprobada de la spec)
    // Incluimos title porque el handler lo requiere
    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title":"Ep movido a show","series_id": series2_id,"meta": podcast_meta()}))
        .await;
    assert_eq!(
        res.status_code().as_u16(),
        400,
        "mover a show sin video debe dar 400, got {}: {}",
        res.status_code(),
        res.text()
    );
}

// T1.3: Despublicar: PUT status=draft sobre episodio published -> status=draft y published_at se conserva.
#[tokio::test]
async fn admin_api_episodes_edit_despublicar() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-t3","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Ep a despublicar","content_md":"hola","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201);
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let pub_res = server
        .post(&format!("/api/admin/episodes/{ep_id}/publish"))
        .json(&json!({"published_at":"2026-01-15T10:00:00Z"}))
        .await;
    assert_eq!(
        pub_res.status_code(),
        200,
        "publicar debe dar 200, got {}: {}",
        pub_res.status_code(),
        pub_res.text()
    );

    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title":"Ep despublicado","status":"draft"}))
        .await;
    assert_eq!(
        res.status_code(),
        200,
        "despublicar debe dar 200, got {}: {}",
        res.status_code(),
        res.text()
    );
    let updated: serde_json::Value = res.json();
    assert!(
        updated["published_at"].is_string(),
        "published_at debe conservarse tras despublicar, got: {}",
        updated
    );
}

// T1.4: Programar.
#[tokio::test]
async fn admin_api_episodes_edit_scheduled_sin_fecha() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-t4","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Ep a programar","content_md":"hola","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201);
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title":"Ep programado sin fecha","status":"scheduled"}))
        .await;
    assert_eq!(
        res.status_code().as_u16(),
        400,
        "scheduled sin fecha debe dar 400, got {}: {}",
        res.status_code(),
        res.text()
    );
}

// T1.4b: Programar con scheduled_at -> status=scheduled y scheduled_at persistida.
#[tokio::test]
async fn admin_api_episodes_edit_scheduled_con_fecha() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-t4b","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Ep a programar","content_md":"hola","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201);
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server.put(&format!("/api/admin/episodes/{ep_id}")).json(&json!({"title":"Ep programado con fecha","status":"scheduled","scheduled_at":"2026-07-01T10:00:00Z"})).await;
    assert_eq!(
        res.status_code(),
        200,
        "scheduled con fecha debe dar 200, got {}: {}",
        res.status_code(),
        res.text()
    );
    let updated: serde_json::Value = res.json();
    assert_eq!(updated["status"], "scheduled", "status debe ser scheduled");
    assert!(
        updated["scheduled_at"].is_string(),
        "scheduled_at debe persistirse"
    );
}

// T1.5: PUT status=published sin published_at (payload y existente None) -> published_at queda ~now.
#[tokio::test]
async fn admin_api_episodes_edit_published_sin_published_at() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-t5","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Ep a publicar sin fecha","content_md":"hola","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201);
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title":"Ep publicado sin fecha explicit","status":"published"}))
        .await;
    assert_eq!(
        res.status_code(),
        200,
        "published sin published_at debe dar 200, got {}: {}",
        res.status_code(),
        res.text()
    );
    let updated: serde_json::Value = res.json();
    assert!(
        updated["published_at"].is_string(),
        "published_at debe estar en la respuesta, got: {}",
        updated
    );
}

// T1.6: Transiciones inválidas.
#[tokio::test]
async fn admin_api_episodes_edit_transiciones_invalidas() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-t6","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201);
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server.post(&format!("/api/admin/series/{series_id}/episodes")).json(&json!({"title":"Ep archivado","content_md":"hola","status":"archived","published_at":"2025-01-01T00:00:00Z","scheduled_at":"2025-06-01T00:00:00Z"})).await;
    assert_eq!(e.status_code(), 201);
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title":"Archived a published","status":"published"}))
        .await;
    assert_eq!(
        res.status_code().as_u16(),
        400,
        "archived->published debe dar 400, got {}: {}",
        res.status_code(),
        res.text()
    );

    let e2 = server.post(&format!("/api/admin/series/{series_id}/episodes")).json(&json!({"title":"Ep archivado 2","content_md":"hola","status":"archived","published_at":"2025-01-01T00:00:00Z","scheduled_at":"2025-06-01T00:00:00Z"})).await;
    assert_eq!(e2.status_code(), 201);
    let ep2: serde_json::Value = e2.json();
    let ep2_id = ep2["id"].as_i64().unwrap();

    let res2 = server
        .put(&format!("/api/admin/episodes/{ep2_id}"))
        .json(&json!({"title":"Archived 2 a scheduled","status":"scheduled"}))
        .await;
    assert_eq!(
        res2.status_code().as_u16(),
        400,
        "archived->scheduled debe dar 400, got {}: {}",
        res2.status_code(),
        res2.text()
    );

    let e3 = server.post(&format!("/api/admin/series/{series_id}/episodes")).json(&json!({"title":"Ep archivado 3","content_md":"hola","status":"archived","published_at":"2025-01-01T00:00:00Z","scheduled_at":"2025-06-01T00:00:00Z"})).await;
    assert_eq!(e3.status_code(), 201);
    let ep3: serde_json::Value = e3.json();
    let ep3_id = ep3["id"].as_i64().unwrap();

    let res3 = server
        .put(&format!("/api/admin/episodes/{ep3_id}"))
        .json(&json!({"title":"Archived 3 a draft","status":"draft"}))
        .await;
    assert_eq!(
        res3.status_code(),
        200,
        "archived->draft debe dar 200, got {}: {}",
        res3.status_code(),
        res3.text()
    );

    let e4 = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Ep no-op","content_md":"hola","status":"draft"}))
        .await;
    assert_eq!(e4.status_code(), 201);
    let ep4: serde_json::Value = e4.json();
    let ep4_id = ep4["id"].as_i64().unwrap();

    let res4 = server
        .put(&format!("/api/admin/episodes/{ep4_id}"))
        .json(&json!({"title":"No-op","status":"draft"}))
        .await;
    assert_eq!(
        res4.status_code(),
        200,
        "mismo estado no-op debe dar 200, got {}: {}",
        res4.status_code(),
        res4.text()
    );
}

// T2.1: scheduled_at con formato inválido -> 400 (la regla RFC3339 aplica también a scheduled_at).
#[tokio::test]
async fn admin_api_episodes_edit_invalid_scheduled_at_format() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-sa","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201, "create series: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Ep fecha mala","content_md":"hola","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201, "create episode: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title":"Ep fecha mala","scheduled_at":"no-es-fecha"}))
        .await;
    assert_eq!(
        res.status_code().as_u16(),
        400,
        "scheduled_at invalido debe dar 400, got {}: {}",
        res.status_code(),
        res.text()
    );
}

// T2.2: mover a la misma serie (series_id igual) -> 200, título actualizado, series_id sin cambios.
#[tokio::test]
async fn admin_api_episodes_edit_mover_misma_serie() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-ms","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201, "create series: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Ep original","content_md":"x","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201, "create episode: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title":"Ep mismo título","series_id": series_id,"status":"draft"}))
        .await;
    assert_eq!(
        res.status_code(),
        200,
        "mover a misma serie debe dar 200, got {}: {}",
        res.status_code(),
        res.text()
    );

    let get_res = server.get(&format!("/api/admin/episodes/{ep_id}")).await;
    assert_eq!(
        get_res.status_code(),
        200,
        "get episode after same-series move: {}",
        get_res.text()
    );
    let got: serde_json::Value = get_res.json();
    assert_eq!(
        got["title"], "Ep mismo título",
        "titulo debe actualizarse, got: {}",
        got["title"]
    );
    assert_eq!(
        got["series_id"].as_i64(),
        Some(series_id),
        "series_id debe seguir siendo el mismo, got: {}",
        got["series_id"]
    );
}

// T2.3: mismo estado con cambios (draft->draft, nuevo título) -> 200.
#[tokio::test]
async fn admin_api_episodes_edit_mismo_estado_cambios() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let s = server
        .post("/api/admin/series")
        .json(&json!({"slug":"blog-me","title":"Blog","type":"post"}))
        .await;
    assert_eq!(s.status_code(), 201, "create series: {}", s.text());
    let series: serde_json::Value = s.json();
    let series_id = series["id"].as_i64().unwrap();

    let e = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&json!({"title":"Viejo título","content_md":"hola","status":"draft"}))
        .await;
    assert_eq!(e.status_code(), 201, "create episode: {}", e.text());
    let ep: serde_json::Value = e.json();
    let ep_id = ep["id"].as_i64().unwrap();

    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title":"Título nuevo","status":"draft"}))
        .await;
    assert_eq!(
        res.status_code(),
        200,
        "mismo estado con cambios debe dar 200, got {}: {}",
        res.status_code(),
        res.text()
    );

    let get_res = server.get(&format!("/api/admin/episodes/{ep_id}")).await;
    assert_eq!(
        get_res.status_code(),
        200,
        "get episode after same-state edit: {}",
        get_res.text()
    );
    let got: serde_json::Value = get_res.json();
    assert_eq!(
        got["title"], "Título nuevo",
        "titulo debe ser Título nuevo, got: {}",
        got["title"]
    );
    assert_eq!(
        got["status"], "draft",
        "status debe seguir siendo draft, got: {}",
        got["status"]
    );
}
