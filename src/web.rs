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
use crate::events::Event;
use crate::public::contact::ContactSender;
use crate::public::templates::TemplateStore;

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
    /// Motor MiniJinja público recargable en caliente (autoescape HTML ON).
    pub templates: Arc<TemplateStore>,
    /// Bus de eventos (comentarios -> federación, etc.).
    pub events: crate::events::EventBus,
    /// Rate limiter para formulario de contacto (eager init)
    pub contact_rate_limiter: Arc<crate::public::contact::ContactRateLimiter>,
    /// Sender override para testing (inyectable en tests unitarios/integration).
    /// En producción es None; en tests se inyecta un mock implementando ContactSender.
    pub contact_sender_override: Option<Arc<dyn ContactSender>>,
}

impl AppState {
    /// Construye el estado compartido (reutilizable por `serve` y `mcp-stdio`).
    pub async fn new(
        db: Database,
        config: AppConfig,
        settings: SettingsStore,
    ) -> AppResult<Arc<Self>> {
        let templates = Arc::new(TemplateStore::new(&db).await?);
        Ok(Arc::new(Self {
            db,
            config,
            settings,
            setup_lock: Arc::new(Mutex::new(())),
            oidc_client: Arc::new(tokio::sync::RwLock::new(None)),
            templates,
            events: crate::events::EventBus::new(),
            contact_rate_limiter: Arc::new(crate::public::contact::ContactRateLimiter::new(5)),
            contact_sender_override: None,
        }))
    }

    /// Construye el estado compartido con un `contact_sender_override` inyectable.
    /// Útil para tests: cuando es `Some(mock)` el handler usará ese mock en lugar
    /// del sender que correspondía por configuración (webhook/SMPT/500).
    pub async fn new_with_sender(
        db: Database,
        config: AppConfig,
        settings: SettingsStore,
        sender_override: Option<Arc<dyn ContactSender>>,
    ) -> AppResult<Arc<Self>> {
        let base = Self::new(db, config, settings).await?;
        // Heredar todos los campos del state base, pero sobreescribir el sender
        Ok(Arc::new(Self {
            db: base.db.clone(),
            config: base.config.clone(),
            settings: base.settings.clone(),
            setup_lock: base.setup_lock.clone(),
            oidc_client: base.oidc_client.clone(),
            templates: base.templates.clone(),
            events: base.events.clone(),
            contact_rate_limiter: base.contact_rate_limiter.clone(),
            // El campo contact_sender_override ya existe en Self; usamos el valor pasado
            // como valor de clase (default) para este constructor. Cada instancia
            // individual tendrá el valor que le pasemos al crear el AppState.
            contact_sender_override: sender_override,
        }))
    }
}

/// Crea el router principal
pub async fn create_router(
    db: Database,
    config: AppConfig,
    settings: SettingsStore,
) -> AppResult<Router> {
    create_router_with_sender(db, config, settings, None).await
}

/// Crea el router principal con sender override opcional (para tests).
pub async fn create_router_with_sender(
    db: Database,
    config: AppConfig,
    settings: SettingsStore,
    sender_override: Option<Arc<dyn ContactSender>>,
) -> AppResult<Router> {
    let state = AppState::new_with_sender(db, config, settings, sender_override).await?;

    // Rutas públicas (sin middleware de setup wizard/auth)
    let public_router = {
        let router = Router::new().with_state(state.clone());
        // Contacto - registrar ANTES de las rutas genéricas /{slug}/
        let router = crate::public::contact::register_contact_routes(router);
        let router = crate::public::handlers::register_public_routes(router)
            .route("/inbox", post(crate::public::inbox::handle_inbox))
            .route("/inbox/", post(crate::public::inbox::handle_inbox))
            .route("/health", get(health))
            .route("/health/", get(health))
            .route("/sitemap.xml", get(crate::public::sitemap::sitemap_index))
            .route(
                "/sitemap/{file}",
                get(crate::public::sitemap::sitemap_child),
            )
            .route("/robots.txt", get(crate::public::sitemap::robots_txt))
            // /feed/ es la URL legacy de WordPress (el pie real enlaza a ella):
            // mismo RSS que /feed.xml.
            .route("/feed/", get(crate::public::sitemap::rss_feed))
            .route("/feed.xml", get(crate::public::sitemap::rss_feed))
            .route("/atom.xml", get(crate::public::sitemap::atom_feed))
            .nest("/api", crate::api::public_routes())
            .fallback(crate::public::redirects::public_fallback)
            .layer(middleware::from_fn_with_state(
                state.clone(),
                crate::public::redirects::trailing_slash_middleware,
            ))
            .layer(middleware::from_fn_with_state(
                state.clone(),
                crate::public::redirects::redirect_middleware,
            ));
        router.with_state(state.clone())
    };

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

    // Suscriptor de eventos: reacciona a CommentApproved disparando federación a Mastodon.
    #[allow(clippy::let_underscore_future)]
    let mut rx = state.events.subscribe();
    let subscriber_state = state.clone();
    #[allow(clippy::let_underscore_future)]
    let _ = tokio::spawn(async move {
        while let Ok(event) = rx.recv().await {
            if let Event::CommentApproved {
                comment_id,
                episode_id,
            } = event
            {
                let _ = crate::integrations::mastodon::federate_comment_to_mastodon(
                    &subscriber_state.db,
                    &subscriber_state.settings,
                    comment_id,
                    episode_id,
                )
                .await;
            }
        }
    });

    // Transporte MCP Streamable HTTP (solo con la feature `mcp`): se monta
    // como router adicional sobre el mismo listener; sin la feature no
    // existe ruta MCP alguna y `/mcp` responde 404 vía el fallback público.
    #[cfg(feature = "mcp")]
    let router = mount_mcp_http_router(router, &state);

    Ok(router)
}

/// Monta el servicio MCP Streamable HTTP sobre el router principal.
///
/// El `http_path` se lee **una sola vez en el arranque** (de la config viva
/// cargada al inicio): cambiarlo en caliente exige reinicio. En cambio
/// `enabled`, `transport` y `bearer_token` sí se leen en vivo en cada
/// request ([`mcp_guard`]). Un path vacío, sin `/` inicial o la raíz cae a
/// `/mcp`; uno que colisione con `/api/*` o `/admin*` no se monta, para no
/// pisar rutas existentes ni anidar sobre todo el árbol.
#[cfg(feature = "mcp")]
fn mount_mcp_http_router(router: Router, state: &Arc<AppState>) -> Router {
    let configured = state.settings.get().mcp.http_path.clone();
    let path = if configured.len() > 1 && configured.starts_with('/') {
        configured
    } else {
        "/mcp".to_string()
    };
    if path.starts_with("/api") || path.starts_with("/admin") {
        return router;
    }
    router.merge(
        Router::new()
            .nest_service(&path, crate::mcp::streamable_http_service(state.clone()))
            .layer(middleware::from_fn_with_state(state.clone(), mcp_guard)),
    )
}

/// Extrae el token de una cabecera `Authorization: Bearer <token>`.
///
/// El esquema es insensible a mayúsculas; cualquier otro esquema, la
/// ausencia de token o un token vacío devuelven `None`.
#[cfg(feature = "mcp")]
fn bearer_token_from(headers: &axum::http::HeaderMap) -> Option<&str> {
    let value = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let token = token.trim();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

/// Comparación del token MCP en tiempo constante (mismo patrón que
/// `emails_match` en `api::auth`).
#[cfg(feature = "mcp")]
#[allow(deprecated)]
fn mcp_token_matches(provided: &str, expected: &str) -> bool {
    if provided.len() != expected.len() {
        return false;
    }
    ring::constant_time::verify_slices_are_equal(provided.as_bytes(), expected.as_bytes()).is_ok()
}

/// Guard del endpoint MCP HTTP: gating runtime fail-closed leído de la
/// config viva en cada request.
///
/// - `mcp.enabled == false` o `mcp.transport != "http"` → **404** (sin
///   servir; el endpoint se comporta como si no existiera).
/// - Sin cabecera `Authorization: Bearer <token>`, con un token distinto o
///   con `mcp.bearer_token` vacío en config → **401** (nunca se sirve sin
///   credencial). La comparación del token es en tiempo constante.
#[cfg(feature = "mcp")]
async fn mcp_guard(
    State(state): State<Arc<AppState>>,
    request: axum::http::Request<Body>,
    next: Next,
) -> Response {
    let mcp = state.settings.get().mcp.clone();
    if !mcp.enabled || mcp.transport != "http" {
        return StatusCode::NOT_FOUND.into_response();
    }
    let unauthorized = || {
        Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .header(header::WWW_AUTHENTICATE, "Bearer")
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::UNAUTHORIZED.into_response())
    };
    if mcp.bearer_token.is_empty() {
        return unauthorized();
    }
    let Some(provided) = bearer_token_from(request.headers()) else {
        return unauthorized();
    };
    if !mcp_token_matches(provided, &mcp.bearer_token) {
        return unauthorized();
    }
    next.run(request).await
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
        let templates = Arc::new(
            crate::public::templates::TemplateStore::new(&db)
                .await
                .unwrap(),
        );
        let state = Arc::new(AppState {
            db,
            config,
            settings,
            setup_lock: Arc::new(tokio::sync::Mutex::new(())),
            oidc_client: Arc::new(tokio::sync::RwLock::new(None)),
            templates,
            events: crate::events::EventBus::new(),
            contact_rate_limiter: Arc::new(crate::public::contact::ContactRateLimiter::new(5)),
            contact_sender_override: None,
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

    #[cfg(feature = "mcp")]
    async fn create_test_series(state: &Arc<AppState>) -> i64 {
        use crate::content::series_repo;
        use crate::models::SeriesType;

        let new_series = series_repo::NewSeries {
            slug: "test-series".to_string(),
            r#type: SeriesType::Show,
            title: "Test Series".to_string(),
            description: Some("A test series".to_string()),
            description_html: None,
            cover_image: None,
            seo_title: None,
            seo_description: None,
            seo_json_ld: None,
            intro_content_md: None,
            intro_content_html: None,
            allow_comments_on_intro: false,
            default_season: 1,
            status: crate::models::series::SeriesStatus::Published,
            template: None,
            episode_template: None,
        };
        let series = series_repo::create(&state.db.write_pool, &new_series)
            .await
            .unwrap();
        series.id
    }

    // --- MCP Streamable HTTP (feature `mcp`) -------------------------------
    // Patrón probado en apimail/tests/mcp_http.rs: initialize abre sesión
    // (Mcp-Session-Id), notifications/initialized y tools/list van con ella.
    // Las respuestas POST son SSE (text/event-stream) y pueden quedar
    // abiertas: se leen por frames hasta el reply del id buscado.

    #[cfg(feature = "mcp")]
    const MCP_TOKEN: &str = "test-mcp-bearer-token";
    #[cfg(feature = "mcp")]
    const MCP_SESSION_HEADER: &str = "mcp-session-id";
    #[cfg(feature = "mcp")]
    const MCP_REQUESTED_VERSION: &str = "2026-07-28";
    #[cfg(feature = "mcp")]
    const MCP_NEGOTIATED_VERSION: &str = "2025-11-25";
    #[cfg(feature = "mcp")]
    const MCP_REPLY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

    #[cfg(feature = "mcp")]
    async fn mcp_test_router(
        enabled: bool,
        transport: &str,
        token: &str,
    ) -> (Router, tempfile::TempDir, Arc<AppState>) {
        let (state, dir) = test_state().await;
        state
            .settings
            .set_many(&[
                (
                    "mcp.enabled",
                    if enabled { "true" } else { "false" },
                    false,
                    "mcp",
                    None,
                ),
                ("mcp.transport", transport, false, "mcp", None),
                ("mcp.bearer_token", token, true, "mcp", None),
                ("mcp.http_path", "/mcp", false, "mcp", None),
            ])
            .await
            .unwrap();
        let router = create_router(
            state.db.clone(),
            state.config.clone(),
            state.settings.clone(),
        )
        .await
        .unwrap();
        (router, dir, state)
    }

    #[cfg(feature = "mcp")]
    async fn post_mcp(
        router: &Router,
        authorization: Option<&str>,
        session: Option<&str>,
        body: &serde_json::Value,
    ) -> axum::http::Response<Body> {
        use axum::http::header;
        let mut builder = Request::builder()
            .method("POST")
            .uri("/mcp")
            .header(header::HOST, "localhost")
            .header(header::ACCEPT, "application/json, text/event-stream")
            .header(header::CONTENT_TYPE, "application/json");
        if let Some(value) = authorization {
            builder = builder.header(header::AUTHORIZATION, value);
        }
        if let Some(value) = session {
            builder = builder.header(MCP_SESSION_HEADER, value);
        }
        router
            .clone()
            .oneshot(
                builder
                    .body(Body::from(body.to_string()))
                    .expect("valid request"),
            )
            .await
            .expect("the router should respond")
    }

    #[cfg(feature = "mcp")]
    fn mcp_initialize_request(id: i64) -> serde_json::Value {
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "initialize",
            "params": {
                "protocolVersion": MCP_REQUESTED_VERSION,
                "capabilities": {},
                "clientInfo": { "name": "skribo-tests", "version": "0.1.0" },
            },
        })
    }

    #[cfg(feature = "mcp")]
    async fn read_sse_reply(mut body: Body, id: i64) -> serde_json::Value {
        use http_body_util::BodyExt;
        use std::time::Instant;
        let deadline = Instant::now() + MCP_REPLY_TIMEOUT;
        let mut buffer = String::new();
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            assert!(
                !remaining.is_zero(),
                "timed out waiting for the reply to {id}; seen so far: {buffer:?}"
            );
            let next = tokio::time::timeout(remaining, body.frame())
                .await
                .unwrap_or_else(|_| {
                    panic!("timed out reading the SSE body; seen so far: {buffer:?}")
                });
            let Some(next) = next else {
                panic!("the SSE stream ended before answering {id}; seen so far: {buffer:?}");
            };
            let frame = next.expect("the SSE frame should be readable");
            if let Ok(data) = frame.into_data() {
                buffer.push_str(&String::from_utf8_lossy(&data));
            }
            for line in buffer.lines() {
                let Some(data) = line.strip_prefix("data:") else {
                    continue;
                };
                let data = data.trim();
                if data.is_empty() {
                    continue;
                }
                let value: serde_json::Value = serde_json::from_str(data)
                    .unwrap_or_else(|e| panic!("the SSE stream carried non-JSON data ({e})"));
                assert_eq!(
                    value["jsonrpc"], "2.0",
                    "the SSE stream carried a non-JSON-RPC message: {value}"
                );
                if value["id"] == serde_json::json!(id) {
                    return value;
                }
            }
        }
    }

    #[cfg(feature = "mcp")]
    fn mcp_result_of(reply: &serde_json::Value, id: i64) -> &serde_json::Value {
        assert_eq!(
            reply["id"],
            serde_json::json!(id),
            "the reply answers a different id: {reply}"
        );
        assert!(
            reply.get("error").is_none(),
            "expected a successful reply to {id}, got: {reply}"
        );
        reply
            .get("result")
            .unwrap_or_else(|| panic!("the reply to {id} carries no result: {reply}"))
    }

    #[cfg(feature = "mcp")]
    #[tokio::test]
    async fn mcp_http_roundtrip_initialize_and_tools_list() {
        let (router, _dir, _state) = mcp_test_router(true, "http", MCP_TOKEN).await;
        let authorization = format!("Bearer {MCP_TOKEN}");

        // 1. initialize: abre sesión y responde SSE con serverInfo skribo.
        let response = post_mcp(
            &router,
            Some(&authorization),
            None,
            &mcp_initialize_request(1),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok()),
            Some("text/event-stream"),
            "a Streamable HTTP reply is an event stream"
        );
        let session = response
            .headers()
            .get(MCP_SESSION_HEADER)
            .and_then(|v| v.to_str().ok())
            .expect("initialize must open a session")
            .to_string();
        let initialize = read_sse_reply(response.into_body(), 1).await;
        let result = mcp_result_of(&initialize, 1);
        assert_eq!(result["protocolVersion"], MCP_NEGOTIATED_VERSION);
        assert_eq!(result["serverInfo"]["name"], "skribo");

        // 2. notifications/initialized dentro de la sesión abierta.
        let notified = post_mcp(
            &router,
            Some(&authorization),
            Some(&session),
            &serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        )
        .await;
        assert_eq!(notified.status(), StatusCode::ACCEPTED);

        // 3. tools/list devuelve exactamente las 6 tools de contenido.
        let list_response = post_mcp(
            &router,
            Some(&authorization),
            Some(&session),
            &serde_json::json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/list",
                "params": {},
            }),
        )
        .await;
        assert_eq!(list_response.status(), StatusCode::OK);
        let list = read_sse_reply(list_response.into_body(), 2).await;
        let result = mcp_result_of(&list, 2);
        let tools = result["tools"].as_array().expect("tools array");
        let mut names: Vec<&str> = tools
            .iter()
            .map(|t| t["name"].as_str().expect("tool name"))
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            vec![
                "create_episode",
                "delete_episode",
                "get_episode",
                "list_episodes",
                "search_episodes",
                "update_episode",
            ]
        );
    }

    #[cfg(feature = "mcp")]
    #[tokio::test]
    async fn mcp_http_missing_or_wrong_token_is_401() {
        let (router, _dir, _state) = mcp_test_router(true, "http", MCP_TOKEN).await;
        for authorization in [
            None,
            Some("Bearer not-the-token"),
            Some("Basic test-mcp-bearer-token"),
            Some("Bearer"),
        ] {
            let response = post_mcp(&router, authorization, None, &mcp_initialize_request(1)).await;
            assert_eq!(
                response.status(),
                StatusCode::UNAUTHORIZED,
                "`{authorization:?}` must not authenticate the MCP endpoint"
            );
        }
    }

    #[cfg(feature = "mcp")]
    #[tokio::test]
    async fn mcp_http_empty_configured_token_is_401() {
        let (router, _dir, _state) = mcp_test_router(true, "http", "").await;
        let response = post_mcp(
            &router,
            Some("Bearer anything"),
            None,
            &mcp_initialize_request(1),
        )
        .await;
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[cfg(feature = "mcp")]
    #[tokio::test]
    async fn mcp_http_disabled_is_404() {
        let (router, _dir, _state) = mcp_test_router(false, "http", MCP_TOKEN).await;
        let response = post_mcp(
            &router,
            Some(&format!("Bearer {MCP_TOKEN}")),
            None,
            &mcp_initialize_request(1),
        )
        .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[cfg(feature = "mcp")]
    async fn mcp_open_session(router: &Router, authorization: &str) -> String {
        let response = post_mcp(
            router,
            Some(authorization),
            None,
            &mcp_initialize_request(1),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let session = response
            .headers()
            .get(MCP_SESSION_HEADER)
            .and_then(|v| v.to_str().ok())
            .expect("initialize must open a session")
            .to_string();
        let _ = read_sse_reply(response.into_body(), 1).await;
        let notified = post_mcp(
            router,
            Some(authorization),
            Some(&session),
            &serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
        )
        .await;
        assert_eq!(notified.status(), StatusCode::ACCEPTED);
        session
    }

    #[cfg(feature = "mcp")]
    async fn mcp_tools_call(
        router: &Router,
        authorization: &str,
        session: &str,
        id: i64,
        name: &str,
        arguments: serde_json::Value,
    ) -> serde_json::Value {
        let response = post_mcp(
            router,
            Some(authorization),
            Some(session),
            &serde_json::json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": "tools/call",
                "params": { "name": name, "arguments": arguments }
            }),
        )
        .await;
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "tools/call {name} should return 200"
        );
        read_sse_reply(response.into_body(), id).await
    }

    #[cfg(feature = "mcp")]
    #[tokio::test]
    async fn mcp_http_tool_call_not_found_and_validation_are_is_error() {
        let (router, _dir, _state) = mcp_test_router(true, "http", MCP_TOKEN).await;
        let authorization = format!("Bearer {MCP_TOKEN}");
        let session = mcp_open_session(&router, &authorization).await;

        let not_found = mcp_tools_call(
            &router,
            &authorization,
            &session,
            10,
            "get_episode",
            serde_json::json!({ "id": "no-existe" }),
        )
        .await;
        let result = mcp_result_of(&not_found, 10);
        assert_eq!(
            result["isError"], true,
            "expected isError for not_found: {not_found}"
        );
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        assert!(
            text.starts_with("not_found:"),
            "expected not_found code, got: {text}"
        );

        let empty_query = mcp_tools_call(
            &router,
            &authorization,
            &session,
            11,
            "search_episodes",
            serde_json::json!({ "q": "   " }),
        )
        .await;
        let result = mcp_result_of(&empty_query, 11);
        // Model B behavior: empty/whitespace query returns all episodes (not error)
        assert_ne!(
            result["isError"], true,
            "search_episodes with empty query should succeed: {empty_query}"
        );
        let text = result["content"][0]["text"].as_str().unwrap_or_default();
        assert!(text.starts_with("{"), "expected JSON response, got: {text}");
    }

    #[cfg(feature = "mcp")]
    #[tokio::test]
    async fn mcp_http_tool_call_success_returns_content() {
        let (router, _dir, state) = mcp_test_router(true, "http", MCP_TOKEN).await;
        let authorization = format!("Bearer {MCP_TOKEN}");
        let session = mcp_open_session(&router, &authorization).await;

        let series_id = create_test_series(&state).await;

        let listed = mcp_tools_call(
            &router,
            &authorization,
            &session,
            20,
            "list_episodes",
            serde_json::json!({ "series_id": series_id, "limit": 10, "offset": 0 }),
        )
        .await;
        let result = mcp_result_of(&listed, 20);
        assert_ne!(
            result["isError"], true,
            "list_posts should succeed: {listed}"
        );
        // structured content should include total
        let structured = &result["structuredContent"];
        assert_eq!(
            structured["total"], 0,
            "empty db should list 0 posts: {listed}"
        );
    }

    #[cfg(feature = "mcp")]
    #[ignore = "premisa legacy: siembra la API admin de posts y asume caché RAM del sitemap, retirada en Fase 3.2 (generación bajo demanda); cobertura equivalente del modelo nuevo en tests/sitemap_feeds_test.rs"]
    #[tokio::test]
    async fn mcp_http_create_and_delete_post_invalidates_sitemap() {
        let (router, _dir, _state) = mcp_test_router(true, "http", MCP_TOKEN).await;
        let authorization = format!("Bearer {MCP_TOKEN}");
        let session = mcp_open_session(&router, &authorization).await;

        let created = mcp_tools_call(
            &router,
            &authorization,
            &session,
            30,
            "create_episode",
            serde_json::json!({
                "slug": "mcp-sitemap-post",
                "post_type": "post",
                "title": "MCP Sitemap",
                "summary": "s",
                "content_md": "# Hola\n\ncontenido",
                "status": "published",
                "visibility": "public",
                "chapter_order": 0,
                "term_slugs": []
            }),
        )
        .await;
        let result = mcp_result_of(&created, 30);
        assert_ne!(
            result["isError"], true,
            "create_post should succeed: {created}"
        );
        let created_value: serde_json::Value =
            serde_json::from_str(result["content"][0]["text"].as_str().expect("text content"))
                .expect("create_post result json");
        let id = created_value["id"].as_str().expect("id").to_string();
        assert_eq!(created_value["slug"], "mcp-sitemap-post");

        let sitemap = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/sitemap.xml")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sitemap.status(), StatusCode::OK);
        let body = axum::body::to_bytes(sitemap.into_body(), usize::MAX)
            .await
            .unwrap();
        let body = String::from_utf8(body.to_vec()).unwrap();
        // sitemap index references children; fetch child 1
        assert!(
            body.contains("/sitemap/1.xml"),
            "sitemap index should reference child: {body}"
        );
        let child = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/sitemap/1.xml")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(child.status(), StatusCode::OK);
        let child_body = axum::body::to_bytes(child.into_body(), usize::MAX)
            .await
            .unwrap();
        let child_body = String::from_utf8(child_body.to_vec()).unwrap();
        assert!(
            child_body.contains("/post/mcp-sitemap-post/"),
            "created post should appear in sitemap: {child_body}"
        );

        let deleted = mcp_tools_call(
            &router,
            &authorization,
            &session,
            31,
            "delete_episode",
            serde_json::json!({ "id": id }),
        )
        .await;
        let result = mcp_result_of(&deleted, 31);
        assert_ne!(
            result["isError"], true,
            "delete_post should succeed: {deleted}"
        );

        let child_after = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/sitemap/1.xml")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(child_after.status(), StatusCode::OK);
        let child_after_body = axum::body::to_bytes(child_after.into_body(), usize::MAX)
            .await
            .unwrap();
        let child_after_body = String::from_utf8(child_after_body.to_vec()).unwrap();
        assert!(
            !child_after_body.contains("/post/mcp-sitemap-post/"),
            "deleted post must disappear from sitemap: {child_after_body}"
        );
    }

    #[cfg(feature = "mcp")]
    #[tokio::test]
    async fn mcp_http_stdio_transport_is_404() {
        let (router, _dir, _state) = mcp_test_router(true, "stdio", MCP_TOKEN).await;
        let response = post_mcp(
            &router,
            Some(&format!("Bearer {MCP_TOKEN}")),
            None,
            &mcp_initialize_request(1),
        )
        .await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }

    #[cfg(not(feature = "mcp"))]
    #[tokio::test]
    async fn mcp_path_without_feature_is_404() {
        let (state, _dir) = test_state().await;
        let router = create_router(
            state.db.clone(),
            state.config.clone(),
            state.settings.clone(),
        )
        .await
        .unwrap();
        let res = router
            .oneshot(Request::builder().uri("/mcp").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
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
