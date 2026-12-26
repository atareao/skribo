//! Admin API tests: campos `template` / `episode_template` en series y episodios.
//! Fase RED (issue #116, spec series-template-cascade): las rutas aún no aceptan
//! estos campos ni los serializan, por lo que los asserts fallarán hasta GREEN.
//!
//! Regla de compilación: solo HTTP + `serde_json::Value` + SQL directo; no se
//! construyen structs nuevos ni se llaman a métodos inexistentes.

use axum_test::TestServer;
use serde_json::{json, Value};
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

/// Crea una serie mínima y devuelve el body JSON de la respuesta.
async fn create_series(server: &mut TestServer, slug: &str, extra: Value) -> Value {
    let mut body = json!({"slug": slug, "title": format!("Serie {slug}"), "type": "post"});
    if let (Some(obj), Some(extra)) = (body.as_object_mut(), extra.as_object()) {
        for (k, v) in extra {
            obj.insert(k.clone(), v.clone());
        }
    }
    let res = server.post("/api/admin/series").json(&body).await;
    assert!(
        res.status_code().is_success(),
        "create series {slug} falló ({}): {}",
        res.status_code(),
        res.text()
    );
    res.json()
}

/// Crea un episodio dentro de `series_id` y devuelve el body JSON.
async fn create_episode(server: &mut TestServer, series_id: i64, extra: Value) -> Value {
    let mut body = json!({
        "title": "Episodio de prueba",
        "content_md": "contenido",
        "status": "draft",
    });
    if let (Some(obj), Some(extra)) = (body.as_object_mut(), extra.as_object()) {
        for (k, v) in extra {
            obj.insert(k.clone(), v.clone());
        }
    }
    let res = server
        .post(&format!("/api/admin/series/{series_id}/episodes"))
        .json(&body)
        .await;
    assert!(
        res.status_code().is_success(),
        "create episode en serie {series_id} falló ({}): {}",
        res.status_code(),
        res.text()
    );
    res.json()
}

// -------------------------------------------------------
// Series: template / episode_template
// -------------------------------------------------------

#[tokio::test]
async fn series_create_with_explicit_templates_roundtrips() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let created = create_series(
        &mut server,
        "tpl-explicit",
        json!({"template": "series.html", "episode_template": "detail.html"}),
    )
    .await;

    assert_eq!(
        created["template"], "series.html",
        "response sin template esperado: {created}"
    );
    assert_eq!(
        created["episode_template"], "detail.html",
        "response sin episode_template esperado: {created}"
    );

    // GET también los expone.
    let id = created["id"].as_i64().expect("serie con id");
    let fetched = server.get(&format!("/api/admin/series/{id}")).await;
    assert_eq!(fetched.status_code(), 200, "GET serie: {}", fetched.text());
    let fetched: Value = fetched.json();
    assert_eq!(
        fetched["template"], "series.html",
        "GET sin template esperado: {fetched}"
    );
    assert_eq!(
        fetched["episode_template"], "detail.html",
        "GET sin episode_template esperado: {fetched}"
    );
}

#[tokio::test]
async fn series_create_accepts_post_episode_template() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // episode_template: "post.html" es válido (seleccionable como detalle).
    let created = create_series(
        &mut server,
        "tpl-post-ep",
        json!({"episode_template": "post.html"}),
    )
    .await;
    assert_eq!(
        created["episode_template"], "post.html",
        "response sin episode_template=post.html: {created}"
    );
}

#[tokio::test]
async fn series_create_without_templates_uses_defaults() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let created = create_series(&mut server, "tpl-defaults", json!({})).await;
    assert_eq!(
        created["template"], "series.html",
        "template por defecto esperado 'series.html': {created}"
    );
    assert!(
        created["episode_template"].is_null(),
        "episode_template por defecto debe ser null: {created}"
    );
}

#[tokio::test]
async fn series_create_rejects_invalid_template() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // "home.html" no es seleccionable como template de serie.
    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug": "tpl-bad-home", "title": "Bad", "type": "post", "template": "home.html"}))
        .await;
    assert_eq!(
        res.status_code(),
        400,
        "template=home.html debería dar 400, fue {}: {}",
        res.status_code(),
        res.text()
    );

    // "post.html" tampoco es plantilla de serie.
    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug": "tpl-bad-post", "title": "Bad", "type": "post", "template": "post.html"}))
        .await;
    assert_eq!(
        res.status_code(),
        400,
        "template=post.html debería dar 400, fue {}: {}",
        res.status_code(),
        res.text()
    );
}

#[tokio::test]
async fn series_create_rejects_invalid_episode_template() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    // "episode.html" no es seleccionable como episode_template.
    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug": "tpl-bad-ep", "title": "Bad", "type": "post", "episode_template": "episode.html"}))
        .await;
    assert_eq!(
        res.status_code(),
        400,
        "episode_template=episode.html debería dar 400, fue {}: {}",
        res.status_code(),
        res.text()
    );

    // "series.html" tampoco es episode_template.
    let res = server
        .post("/api/admin/series")
        .json(&json!({"slug": "tpl-bad-ep2", "title": "Bad", "type": "post", "episode_template": "series.html"}))
        .await;
    assert_eq!(
        res.status_code(),
        400,
        "episode_template=series.html debería dar 400, fue {}: {}",
        res.status_code(),
        res.text()
    );
}

#[tokio::test]
async fn series_update_without_fields_preserves_values() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let created = create_series(
        &mut server,
        "tpl-update",
        json!({"template": "series.html", "episode_template": "detail.html"}),
    )
    .await;
    let id = created["id"].as_i64().expect("serie con id");

    // Update sin tocar los campos de plantilla: deben conservarse.
    // (El payload del handler exige slug/title; la ausencia se exercise en
    // los campos de plantilla, no en los requeridos.)
    let res = server
        .put(&format!("/api/admin/series/{id}"))
        .json(&json!({"slug": "tpl-update", "title": "Titulo nuevo", "type": "post"}))
        .await;
    assert!(res.status_code().is_success(), "PUT serie: {}", res.text());
    let updated: Value = res.json();
    assert_eq!(
        updated["template"], "series.html",
        "update sin template debe conservarlo: {updated}"
    );
    assert_eq!(
        updated["episode_template"], "detail.html",
        "update sin episode_template debe conservarlo: {updated}"
    );
}

#[tokio::test]
async fn series_update_null_episode_template_clears_it() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let created = create_series(
        &mut server,
        "tpl-clear",
        json!({"episode_template": "detail.html"}),
    )
    .await;
    let id = created["id"].as_i64().expect("serie con id");

    let res = server
        .put(&format!("/api/admin/series/{id}"))
        .json(&json!({"slug": "tpl-clear", "title": "Serie tpl-clear", "type": "post", "episode_template": null}))
        .await;
    assert!(res.status_code().is_success(), "PUT serie: {}", res.text());
    let updated: Value = res.json();
    assert!(
        updated["episode_template"].is_null(),
        "episode_template=null debe dejarlo null: {updated}"
    );
}

// -------------------------------------------------------
// Episodios: template (antes template_name)
// -------------------------------------------------------

#[tokio::test]
async fn episode_create_with_detail_template_roundtrips() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let series = create_series(&mut server, "tpl-ep-detail", json!({})).await;
    let series_id = series["id"].as_i64().expect("serie con id");

    let created = create_episode(&mut server, series_id, json!({"template": "detail.html"})).await;

    assert_eq!(
        created["template"], "detail.html",
        "response sin template=detail.html: {created}"
    );
    assert!(
        created.get("template_name").is_none(),
        "la respuesta no debe exponer la clave legacy 'template_name': {created}"
    );

    // GET también expone `template` y no `template_name`.
    let id = created["id"].as_i64().expect("episodio con id");
    let fetched = server.get(&format!("/api/admin/episodes/{id}")).await;
    assert_eq!(
        fetched.status_code(),
        200,
        "GET episodio: {}",
        fetched.text()
    );
    let fetched: Value = fetched.json();
    assert_eq!(
        fetched["template"], "detail.html",
        "GET sin template=detail.html: {fetched}"
    );
    assert!(
        fetched.get("template_name").is_none(),
        "GET no debe exponer 'template_name': {fetched}"
    );
}

#[tokio::test]
async fn episode_create_without_template_is_null() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let series = create_series(&mut server, "tpl-ep-default", json!({})).await;
    let series_id = series["id"].as_i64().expect("serie con id");

    // Sin clave template.
    let created = create_episode(&mut server, series_id, json!({})).await;
    assert!(
        created["template"].is_null(),
        "sin template debe ser null: {created}"
    );

    // Con template explícitamente null (título distinto → slug distinto).
    let created2 = create_episode(
        &mut server,
        series_id,
        json!({"title": "Episodio de prueba null", "template": null}),
    )
    .await;
    assert!(
        created2["template"].is_null(),
        "template=null debe ser null: {created2}"
    );

    // Con template vacío (título distinto → slug distinto).
    let created3 = create_episode(
        &mut server,
        series_id,
        json!({"title": "Episodio de prueba vacio", "template": ""}),
    )
    .await;
    assert!(
        created3["template"].is_null(),
        "template='' debe normalizarse a null: {created3}"
    );
}

#[tokio::test]
async fn episode_create_rejects_invalid_templates() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let series = create_series(&mut server, "tpl-ep-bad", json!({})).await;
    let series_id = series["id"].as_i64().expect("serie con id");

    for bad in ["episode.html", "home.html", "series.html"] {
        let res = server
            .post(&format!("/api/admin/series/{series_id}/episodes"))
            .json(&json!({
                "title": "Ep malo",
                "content_md": "x",
                "status": "draft",
                "template": bad,
            }))
            .await;
        assert_eq!(
            res.status_code(),
            400,
            "template={bad} debería dar 400, fue {}: {}",
            res.status_code(),
            res.text()
        );
    }
}

#[tokio::test]
async fn episode_update_without_template_preserves() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let series = create_series(&mut server, "tpl-ep-update", json!({})).await;
    let series_id = series["id"].as_i64().expect("serie con id");

    let created = create_episode(&mut server, series_id, json!({"template": "detail.html"})).await;
    let ep_id = created["id"].as_i64().expect("episodio con id");

    // Update sin tocar template: se conserva.
    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title": "Ep actualizado", "status": "draft"}))
        .await;
    assert!(
        res.status_code().is_success(),
        "PUT episodio: {}",
        res.text()
    );
    let updated: Value = res.json();
    assert_eq!(
        updated["template"], "detail.html",
        "update sin template debe conservarlo: {updated}"
    );
}

#[tokio::test]
async fn episode_update_null_template_clears_it() {
    let (mut server, _dir, _db, settings) = create_test_server().await;
    auth_cookie(&mut server, &settings);

    let series = create_series(&mut server, "tpl-ep-clear", json!({})).await;
    let series_id = series["id"].as_i64().expect("serie con id");

    let created = create_episode(&mut server, series_id, json!({"template": "detail.html"})).await;
    let ep_id = created["id"].as_i64().expect("episodio con id");

    let res = server
        .put(&format!("/api/admin/episodes/{ep_id}"))
        .json(&json!({"title": "Episodio de prueba", "template": null}))
        .await;
    assert!(
        res.status_code().is_success(),
        "PUT episodio: {}",
        res.text()
    );
    let updated: Value = res.json();
    assert!(
        updated["template"].is_null(),
        "template=null debe dejarlo null: {updated}"
    );
}
