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
use crate::public::sitemap::SitemapCache;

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
    /// Motor MiniJinja público (autoescape HTML ON), construido una vez.
    pub ui: Arc<minijinja::Environment<'static>>,
    /// Caché RAM del sitemap (índice + hijos). `None` = sucio/no construido.
    /// Se sirve sin golpear BD cuando está poblada; se invalida en mutaciones de posts.
    pub sitemap_cache: Arc<tokio::sync::RwLock<Option<SitemapCache>>>,
}

impl AppState {
    /// Construye el estado compartido (reutilizable por `serve` y `mcp-stdio`).
    pub fn new(db: Database, config: AppConfig, settings: SettingsStore) -> AppResult<Arc<Self>> {
        let ui = Arc::new(crate::public::templates::build_environment()?);
        Ok(Arc::new(Self {
            db,
            config,
            settings,
            setup_lock: Arc::new(Mutex::new(())),
            oidc_client: Arc::new(tokio::sync::RwLock::new(None)),
            ui,
            sitemap_cache: Arc::new(tokio::sync::RwLock::new(None)),
        }))
    }
}

/// Crea el router principal
pub async fn create_router(
    db: Database,
    config: AppConfig,
    settings: SettingsStore,
) -> AppResult<Router> {
    let state = AppState::new(db, config, settings)?;

    // Rutas públicas (sin middleware de setup wizard/auth)
    let public_router =
        crate::public::handlers::register_public_routes(Router::new().with_state(state.clone()))
            .route("/health", get(health))
            .route("/sitemap.xml", get(crate::public::sitemap::sitemap_index))
            .route(
                "/sitemap/{file}",
                get(crate::public::sitemap::sitemap_child),
            )
            .route("/robots.txt", get(crate::public::sitemap::robots_txt))
            .route("/feed.xml", get(crate::public::sitemap::rss_feed))
            .route("/atom.xml", get(crate::public::sitemap::atom_feed))
            .route(
                "/podcast/feed.xml",
                get(crate::public::sitemap::podcast_feed),
            )
            .nest("/api", crate::api::public_routes())
            .fallback(crate::public::redirects::public_fallback)
            .layer(middleware::from_fn(
                crate::public::redirects::trailing_slash_middleware,
            ))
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
///
/// Fail-closed: si la lectura en vivo de auth falla (BD), se deniega (401 en
/// API; 500 en SPA) sin validar contra la caché `ArcSwap` (que nunca se
/// refresca con `reset-auth` externo y permitiría sesiones revocadas).
///
/// Nota: la capa exterior `setup_wizard_middleware` lee el estado vivo directamente de la BD (`read_pool`); no inserta `LiveAuthState` en extensions (solo para `/admin*` no-setup). Para `/api/admin*` no pasa por wizard; sigue leyendo en vivo (un SELECT por request, bajo volumen)./// por wizard; sigue leyendo en vivo (un SELECT por request, bajo volumen).
/// Para evitar el doble SELECT en `/admin*` habría que leer ahí y reutilizar;
/// como `auth_middleware` no tiene acceso garantizado a ella para todo
/// `/admin*` (wizard excluye `/admin/setup`/`/admin/assets/` y solo `/admin`),
/// se lee directamente aquí: una sola lectura por capa, sin caché.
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

    // Fail-closed: ante error de BD denegar sin caer a caché.
    let auth = match state.settings.live_auth_state().await {
        Ok(s) => s,
        Err(e) => {
            warn!(error = %e, "auth_middleware: no se pudo leer auth en vivo de BD; denegando (fail-closed)");
            if path.starts_with("/api/") {
                return (
                    StatusCode::UNAUTHORIZED,
                    Json(serde_json::json!({ "error": "unauthorized" })),
                )
                    .into_response();
            }
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::from("Authentication unavailable"))
                .unwrap_or_else(|_| Response::new(Body::empty()));
        }
    };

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
/// `SettingsStore::live_auth_state`): solo rutas admin protegidas
/// (bajo volumen, una lectura por request, sin TTL), para que
/// `skribo reset-auth` —otro proceso que solo toca la BD— reactive el wizard
/// en el siguiente acceso sin reiniciar. Las rutas públicas no pasan por aquí
/// y siguen usando el `ArcSwap`.
///
/// Fail-closed: ante error de BD se comporta como no-completado
/// (302 a `/admin/setup`), nunca asumiendo completado desde la caché.
///
/// Excepciones (no redirige):
/// - `/admin/setup` (la página del wizard)
/// - `/admin/assets/*` (assets estáticos embebidos)
///
/// Nota: NO cubre `/api/admin/*` (empieza por `/api`). Ese espacio lo protege
/// el middleware de auth OIDC.
async fn setup_wizard_middleware(
    State(state): State<Arc<AppState>>,
    request: axum::http::Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path().to_string();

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
    let auth = match state.settings.live_auth_state().await {
        Ok(s) => s,
        Err(e) => {
            warn!(error = %e, "setup_wizard_middleware: no se pudo leer auth en vivo de BD; tratando como no-completado (fail-closed)");
            debug!(
                path,
                "Setup no completado (error BD) → redirect 302 a /admin/setup"
            );
            return redirect_to_setup();
        }
    };

    if !auth.setup_completed {
        debug!(path, "Setup no completado → redirect 302 a /admin/setup");
        return redirect_to_setup();
    }

    // Setup completado → continuar (auth OIDC = Grupo 3, pendiente)
    // La autenticación OIDC la aplica `auth_middleware` (capa interior).
    next.run(request).await
}

fn redirect_to_setup() -> Response {
    Response::builder()
        .status(StatusCode::FOUND)
        .header(header::LOCATION, "/admin/setup")
        .body(Body::empty())
        .unwrap_or_else(|_| Response::new(Body::empty()))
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::settings::SettingsStore;
    use crate::db::Database;
    use axum::extract::State;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    async fn test_state() -> (Arc<AppState>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("test.db");
        let db = Database::new(&db_path).await.unwrap();
        db.migrate().await.unwrap();
        let settings = SettingsStore::new(&db).await.unwrap();
        let config = crate::config::AppConfig {
            host: "127.0.0.1".into(),
            port: 0,
            database_path: db_path.clone(),
            media_dir: dir.path().join("media"),
            log_level: "info".into(),
            log_format: "json".into(),
            trust_proxy: false,
        };
        std::fs::create_dir_all(&config.media_dir).unwrap();
        let state = Arc::new(AppState {
            db,
            config,
            settings,
            setup_lock: Arc::new(tokio::sync::Mutex::new(())),
            oidc_client: Arc::new(tokio::sync::RwLock::new(None)),
            ui: Arc::new(crate::public::templates::build_environment().unwrap()),
            sitemap_cache: Arc::new(tokio::sync::RwLock::new(None)),
        });
        (state, dir)
    }

    async fn configured_state() -> (Arc<AppState>, tempfile::TempDir, String) {
        let (state, dir) = test_state().await;
        let secret = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        state
            .settings
            .set_many(&[
                ("auth.setup_completed", "true", false, "auth", None),
                ("auth.session_secret", secret, true, "auth", None),
                ("auth.admin_email", "admin@example.com", false, "auth", None),
            ])
            .await
            .unwrap();
        (state, dir, secret.to_string())
    }

    fn signed_session_cookie(secret: &str, email: &str) -> String {
        let value = crate::api::auth::session_cookie_value(email, secret).unwrap();
        format!("skribo_session={value}")
    }

    #[tokio::test]
    async fn auth_middleware_fails_closed_on_db_error_api() {
        let (state, _dir, secret) = configured_state().await;
        let cookie = signed_session_cookie(&secret, "admin@example.com");
        // Rompe el pool de lectura: live_auth_state() debe fallar.
        state.settings.read_pool.close().await;

        let router = create_router(
            state.db.clone(),
            state.config.clone(),
            state.settings.clone(),
        )
        .await
        .unwrap();

        let res = router
            .oneshot(
                Request::builder()
                    .uri("/api/admin/me")
                    .header("cookie", cookie)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        // Fail-closed: NO debe validar contra caché (eso devolvería 200).
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn setup_wizard_fails_closed_on_db_error() {
        let (state, _dir, _secret) = configured_state().await;
        state.settings.read_pool.close().await;

        let router = create_router(
            state.db.clone(),
            state.config.clone(),
            state.settings.clone(),
        )
        .await
        .unwrap();

        let res = router
            .oneshot(
                Request::builder()
                    .uri("/admin")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        // Fail-closed: no asumir completado por caché; tratar como no-completado.
        assert_eq!(res.status(), StatusCode::FOUND);
        assert_eq!(
            res.headers().get("location").unwrap().to_str().unwrap(),
            "/admin/setup"
        );
    }

    #[tokio::test]
    async fn get_admin_setup_fails_closed_on_db_error() {
        let (state, _dir, _secret) = configured_state().await;
        state.settings.read_pool.close().await;

        let res = crate::api::get_admin_setup(State(state)).await;
        match res {
            Err(e) => {
                assert_eq!(e.status_code(), StatusCode::INTERNAL_SERVER_ERROR);
            }
            Ok(_) => panic!("get_admin_setup debe fallar cerrando la BD (fail-closed)"),
        }
    }

    #[tokio::test]
    async fn wizard_recompletes_after_external_reset_without_reload() {
        let (state, _dir, _secret) = configured_state().await;

        // Simula reset-auth externo: borra claves en BD sin reload.
        for key in ["auth.setup_completed", "auth.session_secret"] {
            sqlx::query("DELETE FROM settings WHERE key = ?")
                .bind(key)
                .execute(&state.settings.write_pool)
                .await
                .unwrap();
        }

        let router = create_router(
            state.db.clone(),
            state.config.clone(),
            state.settings.clone(),
        )
        .await
        .unwrap();

        let body = serde_json::json!({
            "site_url": "http://localhost:8799",
            "site_title": "E2E",
            "author_name": "Lorenzo",
            "oidc_issuer": "http://localhost:1411",
            "oidc_client_id": "cid",
            "oidc_client_secret": "secret",
            "admin_email": "admin@example.com"
        });
        let res = router
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/admin/setup")
                    .header("content-type", "application/json")
                    .body(Body::from(serde_json::to_vec(&body).unwrap()))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(res.status(), StatusCode::FOUND);
        assert_eq!(
            res.headers().get("location").unwrap().to_str().unwrap(),
            "/auth/oidc/login"
        );

        // El estado vivo refleja el re-completado.
        let live = state.settings.live_auth_state().await.unwrap();
        assert!(live.setup_completed);
        assert!(!live.session_secret.is_empty());
    }
}
