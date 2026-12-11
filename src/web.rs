//! Capa HTTP: router Axum, middlewares, endpoints públicos y admin.

use axum::{response::IntoResponse, routing::get, Json, Router};
use std::sync::Arc;

use crate::config::settings::SettingsStore;
use crate::config::AppConfig;
use crate::db::Database;
use crate::error::AppResult;

/// Estado compartido de la aplicación
#[derive(Clone)]
pub struct AppState {
    #[allow(dead_code)]
    pub db: Database,
    #[allow(dead_code)]
    pub config: AppConfig,
    pub settings: SettingsStore,
}

/// Crea el router principal
pub async fn create_router(
    db: Database,
    config: AppConfig,
    settings: SettingsStore,
) -> AppResult<Router> {
    let state = Arc::new(AppState {
        db,
        config,
        settings,
    });

    let router = Router::new()
        .route("/health", get(health))
        .nest("/api", crate::api::public_routes())
        .nest("/api/admin", crate::api::admin_routes())
        .with_state(state);

    Ok(router)
}

/// Endpoint de salud
async fn health() -> impl IntoResponse {
    Json(serde_json::json!({ "status": "ok" }))
}
