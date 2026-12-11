//! Capa HTTP: router Axum, middlewares, endpoints públicos y admin.

use axum::{
    body::Body,
    extract::State,
    http::{header, StatusCode, Uri},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use rust_embed::RustEmbed;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{debug, warn};

use crate::api::auth::{emails_match, session_email};
use crate::config::settings::SettingsStore;
use crate::config::AppConfig;
use crate::db::Database;
use crate::error::AppResult;

/// Assets de la SPA de admin embebidos (admin-ui/dist)
#[derive(RustEmbed)]
#[folder = "admin-ui/dist/"]
struct AdminUiAssets;

/// Estado compartido de la aplicación
#[derive(Clone)]
pub struct AppState {
    #[allow(dead_code)]
    pub db: Database,
    #[allow(dead_code)]
    pub config: AppConfig,
    pub settings: SettingsStore,
    /// Mutex para serializar check+persist en POST /admin/setup y evitar TOCTOU.
    /// Se usa solo en el handler de setup; el resto de la app no lo toca.
    pub setup_lock: Arc<Mutex<()>>,
    pub oidc_client: Arc<tokio::sync::RwLock<Option<(String, crate::api::auth::OidcClient)>>>,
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
        setup_lock: Arc::new(Mutex::new(())),
        oidc_client: Arc::new(tokio::sync::RwLock::new(None)),
    });

    // Rutas públicas (sin middleware de setup wizard)
    let public_router = Router::new()
        .route("/health", get(health))
        .nest("/api", crate::api::public_routes())
        .with_state(state.clone());

    // Rutas admin con middleware de setup wizard
    let admin_router = Router::new()
        // /admin/setup - GET va al handler que comprueba setup_completed (404 si completado)
        .route("/admin/setup", get(crate::api::get_admin_setup))
        // POST /admin/setup para el formulario del wizard
        .route("/admin/setup", post(crate::api::post_admin_setup))
        .route("/auth/oidc/login", get(crate::api::auth::login))
        .route("/auth/oidc/callback", get(crate::api::auth::callback))
        .route("/auth/oidc/logout", get(crate::api::auth::logout))
        // SPA: servir index.html en /admin (y fallback)
        .route("/admin", get(serve_admin_spa))
        // Assets embebidos
        .route("/admin/assets/{*file}", get(serve_admin_asset))
        // Fallback SPA para rutas desconocidas /admin/*
        .route("/admin/{*path}", get(serve_admin_spa_fallback))
        .nest("/api/admin", crate::api::admin_routes())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            setup_wizard_middleware,
        ))
        .with_state(state.clone());

    let router = Router::new().merge(public_router).merge(admin_router);

    Ok(router)
}

/// Middleware de autenticación OIDC: valida la cookie `skribo_session` en
/// rutas `/admin*` y `/api/admin*`. Excluye `/admin/setup`, `/admin/assets/*`
/// y `/auth/oidc/*`. Sin sesión válida: 401 JSON en `/api/*`, redirect a
/// `/auth/oidc/login` en el resto (SPA).
async fn auth_middleware(
    State(state): State<Arc<AppState>>,
    request: axum::http::Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path().to_string();
    if path == "/admin/setup"
        || path.starts_with("/admin/assets/")
        || path.starts_with("/auth/oidc/")
    {
        return next.run(request).await;
    }
    if !path.starts_with("/admin") && !path.starts_with("/api/admin") {
        return next.run(request).await;
    }

    // Estado vivo de BD (no ArcSwap): un `reset-auth` en otro proceso debe
    // revocar la sesión en el siguiente acceso, sin reiniciar el server.
    let auth = state.settings.live_auth_state_or_cached().await;
    let email = session_email(request.headers(), &auth.session_secret)
        .filter(|e| !auth.admin_email.is_empty() && emails_match(e, &auth.admin_email));

    match email {
        Some(email) => {
            let mut request = request;
            request
                .extensions_mut()
                .insert(crate::api::auth::AdminEmail(email));
            next.run(request).await
        }
        None => {
            if path.starts_with("/api/") {
                (
                    StatusCode::UNAUTHORIZED,
                    Json(serde_json::json!({ "error": "unauthorized" })),
                )
                    .into_response()
            } else {
                Response::builder()
                    .status(StatusCode::FOUND)
                    .header(header::LOCATION, "/auth/oidc/login")
                    .body(Body::empty())
                    .unwrap()
            }
        }
    }
}

/// Middleware: intercepta rutas bajo /admin y redirige a /admin/setup
/// si el setup no está completado (auth.setup_completed == false).
///
/// Lee el estado **en vivo de la BD** (`read_pool`, ver
/// `SettingsStore::live_auth_state_or_cached`): solo rutas admin protegidas
/// (bajo volumen, una lectura por request, sin TTL), para que
/// `skribo reset-auth` —otro proceso que solo toca la BD— reactive el wizard
/// en el siguiente acceso sin reiniciar. Las rutas públicas no pasan por aquí
/// y siguen usando el `ArcSwap`.
///
/// Excepciones (no redirige):
/// - `/admin/setup` (la página del wizard)
/// - `/admin/assets/*` (assets estáticos embebidos)
///
/// Nota: NO cubre `/api/admin/*` (empieza por `/api`). Ese espacio lo protegerá
/// el middleware de auth OIDC en Grupo 3.
async fn setup_wizard_middleware(
    State(state): State<Arc<AppState>>,
    request: axum::http::Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path();

    // Rutas excluidas del middleware
    if path == "/admin/setup" || path.starts_with("/admin/assets/") {
        return next.run(request).await;
    }

    // Solo aplicar a rutas bajo /admin (excluye /api/admin, que protegerá
    // el middleware de auth en Grupo 3)
    if !path.starts_with("/admin") {
        return next.run(request).await;
    }

    // Leer setup_completed en vivo desde BD (reset-auth en caliente)
    let auth = state.settings.live_auth_state_or_cached().await;
    if !auth.setup_completed {
        debug!(path, "Setup no completado → redirect 302 a /admin/setup");
        return Response::builder()
            .status(StatusCode::FOUND)
            .header(header::LOCATION, "/admin/setup")
            .body(Body::empty())
            .unwrap();
    }

    // Setup completado → continuar (auth OIDC = Grupo 3, pendiente)
    // La autenticación OIDC la aplica `auth_middleware` (capa interior).
    next.run(request).await
}

/// Sirve index.html embebido con Content-Type correcto y manejo de errores consistente.
/// Usado por `serve_admin_spa` y `get_admin_setup` (API).
pub(crate) fn serve_embedded_index() -> Response {
    match AdminUiAssets::get("index.html") {
        Some(content) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .body(Body::from(content.data.to_vec()))
            .unwrap(),
        None => {
            warn!("index.html no encontrado en assets embebidos");
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::from("Admin UI no disponible"))
                .unwrap()
        }
    }
}

/// Sirve la SPA embebida (index.html) para /admin y /admin/setup
async fn serve_admin_spa() -> impl IntoResponse {
    serve_embedded_index()
}

/// Sirve assets embebidos bajo /admin/assets/*
async fn serve_admin_asset(uri: Uri) -> impl IntoResponse {
    // Extraer path del asset (ej: "/admin/assets/index.js" -> "assets/index.js")
    let path = uri.path();
    let asset_path = path.strip_prefix("/admin/").unwrap_or(path);

    match AdminUiAssets::get(asset_path) {
        Some(content) => {
            // Inferir Content-Type por extensión
            let content_type = mime_guess::from_path(asset_path)
                .first_or_text_plain()
                .to_string();
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, content_type)
                .body(Body::from(content.data.to_vec()))
                .unwrap()
        }
        None => {
            debug!(asset_path, "Asset no encontrado");
            Response::builder()
                .status(StatusCode::NOT_FOUND)
                .body(Body::from("Asset no encontrado"))
                .unwrap()
        }
    }
}

/// Fallback SPA: sirve index.html para rutas /admin/* desconocidas
/// (no api, no assets). Permite routing client-side en React.
async fn serve_admin_spa_fallback() -> impl IntoResponse {
    serve_admin_spa().await
}

/// Endpoint de salud
async fn health() -> impl IntoResponse {
    Json(serde_json::json!({ "status": "ok" }))
}
