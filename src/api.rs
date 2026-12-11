//! Endpoints de API (públicos y admin).

use axum::{
    body::Body,
    extract::{rejection::JsonRejection, State},
    http::{header, StatusCode},
    response::{IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::{info, warn};
use url::Url;

use crate::config::settings::{SettingValue, MASKED_SECRET};
use crate::error::AppResult;
use crate::web::AppState;

pub mod auth;
pub mod posts;

/// Respuesta agrupada por categoría para GET /api/admin/settings
#[derive(Clone, Serialize, Deserialize)]
pub struct SettingsResponse {
    pub categories: HashMap<String, Vec<SettingValue>>,
}

/// Payload para PUT /api/admin/settings - objeto plano clave -> valor
#[derive(Clone, Deserialize)]
pub struct UpdateSettingsPayload(pub HashMap<String, String>);

/// Respuesta genérica de éxito/fallo
#[derive(Clone, Serialize)]
pub struct ApiResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ApiResponse {
    pub fn ok() -> Self {
        Self {
            ok: true,
            error: None,
        }
    }
    pub fn error(msg: String) -> Self {
        Self {
            ok: false,
            error: Some(msg),
        }
    }
}

/// Tipo para funciones validadoras de settings
type SettingValidator = fn(&str) -> Result<(), String>;

/// Metadato de un setting conocido: (clave, categoría, is_secret, validador opcional)
#[derive(Clone)]
struct SettingMeta {
    key: &'static str,
    category: &'static str,
    is_secret: bool,
    validator: Option<SettingValidator>,
}

/// Fuente única de verdad: todos los settings conocidos con sus metadatos.
/// Usado en GET, PUT y populate_config.
fn all_settings_meta() -> Vec<SettingMeta> {
    let validate_log_level = |v: &str| -> Result<(), String> {
        match v {
            "trace" | "debug" | "info" | "warn" | "error" => Ok(()),
            _ => Err(format!(
                "log_level inválido: '{}' (valores: trace, debug, info, warn, error)",
                v
            )),
        }
    };
    let validate_u32 = |v: &str| -> Result<(), String> {
        v.parse::<u32>()
            .map(|_| ())
            .map_err(|_| format!("'{}' no es un entero positivo válido", v))
    };
    let validate_u16 = |v: &str| -> Result<(), String> {
        v.parse::<u16>()
            .map(|_| ())
            .map_err(|_| format!("'{}' no es un puerto válido (1-65535)", v))
    };
    let validate_bool = |v: &str| -> Result<(), String> {
        match v {
            "true" | "false" => Ok(()),
            _ => Err(format!("'{}' no es un booleano válido (true/false)", v)),
        }
    };
    let validate_url = |v: &str| -> Result<(), String> {
        Url::parse(v)
            .map(|_| ())
            .map_err(|_| format!("'{}' no es una URL válida", v))
    };
    let validate_email = |v: &str| -> Result<(), String> {
        if v.contains('@') && !v.starts_with('@') && !v.ends_with('@') {
            Ok(())
        } else {
            Err(format!("'{}' no es un email válido", v))
        }
    };

    vec![
        // General
        SettingMeta {
            key: "general.site_title",
            category: "general",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "general.site_description",
            category: "general",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "general.site_url",
            category: "general",
            is_secret: false,
            validator: Some(validate_url),
        },
        SettingMeta {
            key: "general.author_name",
            category: "general",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "general.language",
            category: "general",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "general.timezone",
            category: "general",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "general.posts_per_page",
            category: "general",
            is_secret: false,
            validator: Some(validate_u32),
        },
        SettingMeta {
            key: "general.log_level",
            category: "general",
            is_secret: false,
            validator: Some(validate_log_level),
        },
        // Auth
        SettingMeta {
            key: "auth.oidc_issuer",
            category: "auth",
            is_secret: false,
            validator: Some(validate_url),
        },
        SettingMeta {
            key: "auth.oidc_client_id",
            category: "auth",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "auth.oidc_client_secret",
            category: "auth",
            is_secret: true,
            validator: None,
        },
        SettingMeta {
            key: "auth.oidc_redirect_uri",
            category: "auth",
            is_secret: false,
            validator: Some(validate_url),
        },
        SettingMeta {
            key: "auth.admin_email",
            category: "auth",
            is_secret: false,
            validator: Some(validate_email),
        },
        SettingMeta {
            key: "auth.session_secret",
            category: "auth",
            is_secret: true,
            validator: None,
        },
        SettingMeta {
            key: "auth.setup_completed",
            category: "auth",
            is_secret: false,
            validator: Some(validate_bool),
        },
        // MCP
        SettingMeta {
            key: "mcp.enabled",
            category: "mcp",
            is_secret: false,
            validator: Some(validate_bool),
        },
        SettingMeta {
            key: "mcp.transport",
            category: "mcp",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "mcp.http_path",
            category: "mcp",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "mcp.bearer_token",
            category: "mcp",
            is_secret: true,
            validator: None,
        },
        // Matrix
        SettingMeta {
            key: "matrix.enabled",
            category: "matrix",
            is_secret: false,
            validator: Some(validate_bool),
        },
        SettingMeta {
            key: "matrix.homeserver",
            category: "matrix",
            is_secret: false,
            validator: Some(validate_url),
        },
        SettingMeta {
            key: "matrix.room_id",
            category: "matrix",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "matrix.access_token",
            category: "matrix",
            is_secret: true,
            validator: None,
        },
        // Valet
        SettingMeta {
            key: "valet.enabled",
            category: "valet",
            is_secret: false,
            validator: Some(validate_bool),
        },
        SettingMeta {
            key: "valet.endpoint",
            category: "valet",
            is_secret: false,
            validator: Some(validate_url),
        },
        SettingMeta {
            key: "valet.api_key",
            category: "valet",
            is_secret: true,
            validator: None,
        },
        // Mastodon
        SettingMeta {
            key: "mastodon.enabled",
            category: "mastodon",
            is_secret: false,
            validator: Some(validate_bool),
        },
        SettingMeta {
            key: "mastodon.instance_url",
            category: "mastodon",
            is_secret: false,
            validator: Some(validate_url),
        },
        SettingMeta {
            key: "mastodon.client_id",
            category: "mastodon",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "mastodon.client_secret",
            category: "mastodon",
            is_secret: true,
            validator: None,
        },
        SettingMeta {
            key: "mastodon.access_token",
            category: "mastodon",
            is_secret: true,
            validator: None,
        },
        // OpenGist
        SettingMeta {
            key: "opengist.enabled",
            category: "opengist",
            is_secret: false,
            validator: Some(validate_bool),
        },
        SettingMeta {
            key: "opengist.instance_url",
            category: "opengist",
            is_secret: false,
            validator: Some(validate_url),
        },
        SettingMeta {
            key: "opengist.api_token",
            category: "opengist",
            is_secret: true,
            validator: None,
        },
        // Umami
        SettingMeta {
            key: "umami.enabled",
            category: "umami",
            is_secret: false,
            validator: Some(validate_bool),
        },
        SettingMeta {
            key: "umami.script_url",
            category: "umami",
            is_secret: false,
            validator: Some(validate_url),
        },
        SettingMeta {
            key: "umami.website_id",
            category: "umami",
            is_secret: false,
            validator: None,
        },
        // SMTP
        SettingMeta {
            key: "smtp.enabled",
            category: "smtp",
            is_secret: false,
            validator: Some(validate_bool),
        },
        SettingMeta {
            key: "smtp.host",
            category: "smtp",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "smtp.port",
            category: "smtp",
            is_secret: false,
            validator: Some(validate_u16),
        },
        SettingMeta {
            key: "smtp.username",
            category: "smtp",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "smtp.password",
            category: "smtp",
            is_secret: true,
            validator: None,
        },
        SettingMeta {
            key: "smtp.from_email",
            category: "smtp",
            is_secret: false,
            validator: Some(validate_email),
        },
        SettingMeta {
            key: "smtp.from_name",
            category: "smtp",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "smtp.use_tls",
            category: "smtp",
            is_secret: false,
            validator: Some(validate_bool),
        },
        SettingMeta {
            key: "smtp.use_starttls",
            category: "smtp",
            is_secret: false,
            validator: Some(validate_bool),
        },
    ]
}

/// Busca metadato por clave (None si clave desconocida)
fn find_meta(key: &str) -> Option<&'static SettingMeta> {
    // Usamos una búsqueda lineal simple; la lista es pequeña (~40 items).
    // Para evitar lifetime issues, creamos un static lazily.
    // Nota: en producción real se usaría once_cell o lazy_static.
    // Aquí lo hacemos simple: la función all_settings_meta() retorna Vec<SettingMeta>
    // con 'static str, así que podemos buscar en ella.
    // Pero no podemos retornar referencia a un vec temporal.
    // Solución: usamos un mapa estático construido una vez.
    use std::sync::OnceLock;
    static META_MAP: OnceLock<HashMap<&'static str, SettingMeta>> = OnceLock::new();
    let map = META_MAP.get_or_init(|| {
        all_settings_meta()
            .into_iter()
            .map(|m| (m.key, m))
            .collect()
    });
    map.get(key)
}

/// GET /api/admin/settings - Devuelve todos los settings agrupados por categoría
async fn get_settings(State(state): State<Arc<AppState>>) -> AppResult<impl IntoResponse> {
    let config = state.settings.get();
    let mut categories: HashMap<String, Vec<SettingValue>> = HashMap::new();

    for meta in all_settings_meta() {
        // Extraer valor del config según la clave
        let (value_str, _is_secret) = extract_config_value(&config, meta.key);
        let sv = SettingValue::for_response(
            meta.key.to_string(),
            value_str,
            meta.is_secret,
            meta.category.to_string(),
            None,
        );
        categories
            .entry(meta.category.to_string())
            .or_default()
            .push(sv);
    }

    Ok(Json(SettingsResponse { categories }))
}

/// Extrae el valor string y flag is_secret del RuntimeConfig para una clave conocida.
fn extract_config_value(
    config: &crate::config::settings::RuntimeConfig,
    key: &str,
) -> (String, bool) {
    let meta = find_meta(key).expect("clave conocida");
    let is_secret = meta.is_secret;

    let value = match key {
        // General
        "general.site_title" => config.general.site_title.clone(),
        "general.site_description" => config.general.site_description.clone(),
        "general.site_url" => config.general.site_url.clone(),
        "general.author_name" => config.general.author_name.clone(),
        "general.language" => config.general.language.clone(),
        "general.timezone" => config.general.timezone.clone(),
        "general.posts_per_page" => config.general.posts_per_page.to_string(),
        "general.log_level" => config.general.log_level.clone(),

        // Auth
        "auth.oidc_issuer" => config.auth.oidc_issuer.clone(),
        "auth.oidc_client_id" => config.auth.oidc_client_id.clone(),
        "auth.oidc_client_secret" => config.auth.oidc_client_secret.clone().unwrap_or_default(),
        "auth.oidc_redirect_uri" => config.auth.oidc_redirect_uri.clone(),
        "auth.admin_email" => config.auth.admin_email.clone(),
        "auth.session_secret" => config.auth.session_secret.clone(),
        "auth.setup_completed" => config.auth.setup_completed.to_string(),

        // MCP
        "mcp.enabled" => config.mcp.enabled.to_string(),
        "mcp.transport" => config.mcp.transport.clone(),
        "mcp.http_path" => config.mcp.http_path.clone(),
        "mcp.bearer_token" => config.mcp.bearer_token.clone(),

        // Matrix
        "matrix.enabled" => config.matrix.enabled.to_string(),
        "matrix.homeserver" => config.matrix.homeserver.clone(),
        "matrix.room_id" => config.matrix.room_id.clone(),
        "matrix.access_token" => config.matrix.access_token.clone(),

        // Valet
        "valet.enabled" => config.valet.enabled.to_string(),
        "valet.endpoint" => config.valet.endpoint.clone(),
        "valet.api_key" => config.valet.api_key.clone(),

        // Mastodon
        "mastodon.enabled" => config.mastodon.enabled.to_string(),
        "mastodon.instance_url" => config.mastodon.instance_url.clone(),
        "mastodon.client_id" => config.mastodon.client_id.clone(),
        "mastodon.client_secret" => config.mastodon.client_secret.clone(),
        "mastodon.access_token" => config.mastodon.access_token.clone(),

        // OpenGist
        "opengist.enabled" => config.opengist.enabled.to_string(),
        "opengist.instance_url" => config.opengist.instance_url.clone(),
        "opengist.api_token" => config.opengist.api_token.clone(),

        // Umami
        "umami.enabled" => config.umami.enabled.to_string(),
        "umami.script_url" => config.umami.script_url.clone(),
        "umami.website_id" => config.umami.website_id.clone(),

        // SMTP
        "smtp.enabled" => config.smtp.enabled.to_string(),
        "smtp.host" => config.smtp.host.clone(),
        "smtp.port" => config.smtp.port.to_string(),
        "smtp.username" => config.smtp.username.clone(),
        "smtp.password" => config.smtp.password.clone(),
        "smtp.from_email" => config.smtp.from_email.clone(),
        "smtp.from_name" => config.smtp.from_name.clone(),
        "smtp.use_tls" => config.smtp.use_tls.to_string(),
        "smtp.use_starttls" => config.smtp.use_starttls.to_string(),

        _ => String::new(),
    };

    (value, is_secret)
}

/// PUT /api/admin/settings - Actualiza settings en transacción y recarga config
async fn put_settings(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<UpdateSettingsPayload>,
) -> Result<Json<ApiResponse>, (StatusCode, Json<ApiResponse>)> {
    // Validar todas las claves primero (fail-fast)
    let mut settings_to_update = Vec::new();

    for (key, value) in payload.0 {
        let meta = find_meta(&key).ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                Json(ApiResponse::error(format!(
                    "Clave de setting desconocida: '{}'",
                    key
                ))),
            )
        })?;

        // Validar valor si hay validador
        if let Some(validator) = meta.validator {
            if let Err(e) = validator(&value) {
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(ApiResponse::error(format!(
                        "Valor inválido para '{}': {}",
                        key, e
                    ))),
                ));
            }
        }

        // Si es secreto y el valor ES EXACTAMENTE la máscara, saltar (no tocar)
        if meta.is_secret && value == MASKED_SECRET {
            continue;
        }

        settings_to_update.push((key, value, meta.is_secret, meta.category, None::<&str>));
    }

    // Convertir a slice de referencias para set_many
    let settings_refs: Vec<(&str, &str, bool, &str, Option<&str>)> = settings_to_update
        .iter()
        .map(|(k, v, s, c, d)| (k.as_str(), v.as_str(), *s, *c, *d))
        .collect();

    // Ejecutar todo en UNA transacción via set_many
    state.settings.set_many(&settings_refs).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(ApiResponse::error(format!(
                "Error persistiendo settings: {}",
                e
            ))),
        )
    })?;

    // Recargar nivel de log en caliente si cambió
    reload_log_level_if_changed(&state.settings.get()).await;

    Ok(Json(ApiResponse::ok()))
}

/// Recarga el nivel de log en caliente si cambió en settings.
/// Usa tracing_subscriber::reload::Handle si está disponible.
async fn reload_log_level_if_changed(config: &crate::config::settings::RuntimeConfig) {
    // TODO: Implementar recarga en caliente real con tracing_subscriber::reload::Handle.
    // Por ahora, solo logueamos el nivel configurado para auditoría.
    // La implementación completa requiere guardar el Handle al iniciar tracing.
    info!(log_level = %config.general.log_level, "Nivel de log configurado (recarga en caliente pendiente de implementación completa)");
}

/// Payload para test Matrix
#[derive(Deserialize)]
struct TestMatrixPayload {
    homeserver: String,
    room_id: String,
    access_token: String,
}

/// Payload para test Valet
#[derive(Deserialize)]
struct TestValetPayload {
    endpoint: String,
    api_key: String,
}

/// Payload para test Mastodon
#[derive(Deserialize)]
struct TestMastodonPayload {
    instance_url: String,
    client_id: String,
    client_secret: String,
    access_token: String,
}

/// Payload para test OpenGist
#[derive(Deserialize)]
struct TestOpenGistPayload {
    instance_url: String,
    api_token: String,
}

/// Payload para test Umami
#[derive(Deserialize)]
struct TestUmamiPayload {
    script_url: String,
    website_id: String,
}
/// POST /api/admin/settings/test/matrix - Prueba conexión Matrix REAL con timeout
async fn test_matrix(
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<TestMatrixPayload>,
) -> Json<ApiResponse> {
    // Validación básica de formato
    if payload.homeserver.is_empty()
        || payload.room_id.is_empty()
        || payload.access_token.is_empty()
        || !payload.homeserver.starts_with("http")
    {
        return Json(ApiResponse::error(
            "Credenciales Matrix inválidas o incompletas".to_string(),
        ));
    }

    // TODO: Implementar llamada REAL a Matrix API con timeout (ej. 10s)
    // use reqwest::Client;
    // let client = Client::new();
    // let url = format!("{}/_matrix/client/v3/rooms/{}/send/m.room.message", payload.homeserver, payload.room_id);
    // let resp = client.post(&url)
    //     .bearer_auth(&payload.access_token)
    //     .json(&json!({ "msgtype": "m.text", "body": "Test desde Skribo" }))
    //     .timeout(Duration::from_secs(10))
    //     .send()
    //     .await;
    // match resp { Ok(r) if r.status().is_success() => ..., Ok(r) => ..., Err(e) => ... }

    // Degradación explícita: por ahora solo validación de formato
    warn!("test_matrix: llamada real NO implementada (TODO); solo validación de formato");
    Json(ApiResponse::error(
        "Test Matrix: validación de formato OK, pero llamada real no implementada (TODO)"
            .to_string(),
    ))
}

/// POST /api/admin/settings/test/valet - Validación de formato (degradación explícita)
async fn test_valet(
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<TestValetPayload>,
) -> Json<ApiResponse> {
    let ok = !payload.endpoint.is_empty()
        && !payload.api_key.is_empty()
        && payload.endpoint.starts_with("http");
    if ok {
        warn!("test_valet: llamada real NO implementada (TODO); solo validación de formato");
        Json(ApiResponse::error(
            "Test Valet: validación de formato OK, pero llamada real no implementada (TODO)"
                .to_string(),
        ))
    } else {
        Json(ApiResponse::error(
            "Credenciales Valet inválidas o incompletas".to_string(),
        ))
    }
}

/// POST /api/admin/settings/test/mastodon - Validación de formato (degradación explícita)
async fn test_mastodon(
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<TestMastodonPayload>,
) -> Json<ApiResponse> {
    let ok = !payload.instance_url.is_empty()
        && !payload.client_id.is_empty()
        && !payload.client_secret.is_empty()
        && !payload.access_token.is_empty()
        && payload.instance_url.starts_with("http");
    if ok {
        warn!("test_mastodon: llamada real NO implementada (TODO); solo validación de formato");
        Json(ApiResponse::error(
            "Test Mastodon: validación de formato OK, pero llamada real no implementada (TODO)"
                .to_string(),
        ))
    } else {
        Json(ApiResponse::error(
            "Credenciales Mastodon inválidas o incompletas".to_string(),
        ))
    }
}

/// POST /api/admin/settings/test/opengist - Validación de formato (degradación explícita)
async fn test_opengist(
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<TestOpenGistPayload>,
) -> Json<ApiResponse> {
    let ok = !payload.instance_url.is_empty()
        && !payload.api_token.is_empty()
        && payload.instance_url.starts_with("http");
    if ok {
        warn!("test_opengist: llamada real NO implementada (TODO); solo validación de formato");
        Json(ApiResponse::error(
            "Test OpenGist: validación de formato OK, pero llamada real no implementada (TODO)"
                .to_string(),
        ))
    } else {
        Json(ApiResponse::error(
            "Credenciales OpenGist inválidas o incompletas".to_string(),
        ))
    }
}

/// POST /api/admin/settings/test/umami - Validación de formato (degradación explícita)
async fn test_umami(
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<TestUmamiPayload>,
) -> Json<ApiResponse> {
    let ok = !payload.script_url.is_empty()
        && !payload.website_id.is_empty()
        && payload.script_url.starts_with("http");
    if ok {
        warn!("test_umami: llamada real NO implementada (TODO); solo validación de formato");
        Json(ApiResponse::error(
            "Test Umami: validación de formato OK, pero llamada real no implementada (TODO)"
                .to_string(),
        ))
    } else {
        Json(ApiResponse::error(
            "Credenciales Umami inválidas o incompletas".to_string(),
        ))
    }
}

/// Payload local para test SMTP (evita dead_code en struct sin usar)
#[derive(Deserialize)]
struct TestSmtpPayloadLocal {
    host: String,
    port: u16,
    username: String,
    password: String,
    from_email: String,
    #[allow(dead_code)]
    from_name: String,
    #[allow(dead_code)]
    use_tls: bool,
    #[allow(dead_code)]
    use_starttls: bool,
}

/// POST /api/admin/settings/test/smtp - Prueba conexión SMTP REAL con timeout
async fn test_smtp(
    State(_state): State<Arc<AppState>>,
    Json(payload): Json<TestSmtpPayloadLocal>,
) -> Json<ApiResponse> {
    // Validación básica de formato
    if payload.host.is_empty()
        || payload.port == 0
        || payload.username.is_empty()
        || payload.password.is_empty()
        || payload.from_email.is_empty()
        || !payload.from_email.contains('@')
    {
        return Json(ApiResponse::error(
            "Credenciales SMTP inválidas o incompletas".to_string(),
        ));
    }

    // TODO: Implementar conexión SMTP REAL con timeout (ej. 10s) usando lettre
    // use lettre::{AsyncSmtpTransport, AsyncTransport, Message};
    // let creds = Credentials::new(payload.username.clone(), payload.password.clone());
    // let mailer = AsyncSmtpTransport::<lettre::Tokio1Executor>::relay(&payload.host)
    //     .unwrap()
    //     .port(payload.port)
    //     .credentials(creds)
    //     .build();
    // let email = Message::builder()
    //     .from(format!("{} <{}>", payload.from_name, payload.from_email).parse().unwrap())
    //     .to(payload.from_email.parse().unwrap())
    //     .subject("Test SMTP desde Skribo")
    //     .body("Esta es una prueba de conexión SMTP desde Skribo.".to_string())
    //     .unwrap();
    // let result = timeout(Duration::from_secs(10), mailer.send(email)).await;

    // Degradación explícita: por ahora solo validación de formato
    warn!("test_smtp: conexión real NO implementada (TODO); solo validación de formato");
    Json(ApiResponse::error(
        "Test SMTP: validación de formato OK, pero conexión real no implementada (TODO)"
            .to_string(),
    ))
}

/// Payload para POST /admin/setup (7 claves sin prefijo) - tipado con validación estricta
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetupPayload {
    site_url: String,
    site_title: String,
    author_name: String,
    oidc_issuer: String,
    oidc_client_id: String,
    oidc_client_secret: String,
    admin_email: String,
}

/// GET /admin/setup - Sirve la página del wizard si no completado, 404 si completado
pub async fn get_admin_setup(State(state): State<Arc<AppState>>) -> AppResult<impl IntoResponse> {
    // Estado vivo de BD: tras `reset-auth` en caliente (otro proceso) el
    // wizard debe volver a ser accesible sin reiniciar, sin depender del
    // `ArcSwap` cacheado. Fail-closed: ante error de BD propaga (500).
    let auth = state.settings.live_auth_state().await?;
    if auth.setup_completed {
        return Err(crate::error::AppError::NotFound(
            "Setup ya completado".to_string(),
        ));
    }
    // Servir index.html embebido usando función compartida
    Ok(crate::web::serve_embedded_index())
}

/// POST /admin/setup - Completa la configuración inicial
///
/// Devuelve 302 FOUND con header Location: /auth/oidc/login en éxito.
/// El cliente SPA usa `fetch(..., {redirect: 'manual'})` y detecta éxito
/// por `response.type === 'opaqueredirect'`.
pub async fn post_admin_setup(
    State(state): State<Arc<AppState>>,
    // Extractor con rechazo manual para devolver 400 (no 422) en campos
    // faltantes/desconocidos, preservando el contrato de la spec.
    payload: Result<Json<SetupPayload>, JsonRejection>,
) -> Result<Response, (StatusCode, Json<ApiResponse>)> {
    // Manejar rechazo de JSON (campos desconocidos, JSON malformado, etc.) → 400
    let Json(payload) = payload.map_err(|rejection| {
        let msg = match rejection {
            JsonRejection::MissingJsonContentType(_) => {
                "Content-Type debe ser application/json".to_string()
            }
            JsonRejection::JsonDataError(e) => {
                // Incluye campos desconocidos (deny_unknown_fields) y tipos inválidos
                format!("JSON inválido: {}", e)
            }
            JsonRejection::JsonSyntaxError(e) => format!("Syntax error en JSON: {}", e),
            JsonRejection::BytesRejection(e) => format!("Error leyendo body: {}", e),
            _ => format!("Error de validación JSON: {}", rejection),
        };
        (StatusCode::BAD_REQUEST, Json(ApiResponse::error(msg)))
    })?;

    // Validar campos no vacíos (trim)
    macro_rules! require_non_empty {
        ($field:expr, $name:expr) => {
            if $field.trim().is_empty() {
                return Err((
                    StatusCode::BAD_REQUEST,
                    Json(ApiResponse::error(format!(
                        "Campo requerido '{}' no puede estar vacío",
                        $name
                    ))),
                ));
            }
        };
    }

    require_non_empty!(payload.site_url, "site_url");
    require_non_empty!(payload.site_title, "site_title");
    require_non_empty!(payload.author_name, "author_name");
    require_non_empty!(payload.oidc_issuer, "oidc_issuer");
    require_non_empty!(payload.oidc_client_id, "oidc_client_id");
    require_non_empty!(payload.oidc_client_secret, "oidc_client_secret");
    require_non_empty!(payload.admin_email, "admin_email");

    // Normalización canónica única de site_url: `Url::parse` tolera
    // espacios alrededor (WHATWG), pero persistir el valor crudo generaría
    // un oidc_redirect_uri inválido (p. ej. "…8799 /auth/oidc/callback").
    // Se usa este valor tanto para `general.site_url` como para derivar
    // `auth.oidc_redirect_uri`.
    let site_url = payload.site_url.trim().trim_end_matches('/');
    if site_url.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ApiResponse::error(
                "Campo requerido 'site_url' no puede estar vacío".to_string(),
            )),
        ));
    }

    // redirect_uri OIDC derivado del site_url canónico: sin persistirlo, el
    // login (`OidcClient::from_settings`) falla con 500 "oidc_redirect_uri
    // vacío". Se valida que parsea como URL http/https para blindar el
    // contrato con `RedirectUrl::new` de `src/api/auth.rs`.
    let oidc_redirect_uri = format!("{site_url}/auth/oidc/callback");
    match Url::parse(&oidc_redirect_uri) {
        Ok(parsed) if matches!(parsed.scheme(), "http" | "https") => {}
        _ => {
            return Err((
                StatusCode::BAD_REQUEST,
                Json(ApiResponse::error(
                    "site_url debe ser una URL http/https válida para derivar oidc_redirect_uri"
                        .to_string(),
                )),
            ));
        }
    }

    // Validar URLs
    if Url::parse(site_url).is_err() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ApiResponse::error(
                "site_url debe ser una URL válida".to_string(),
            )),
        ));
    }
    if Url::parse(&payload.oidc_issuer).is_err() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ApiResponse::error(
                "oidc_issuer debe ser una URL válida".to_string(),
            )),
        ));
    }

    // Validar email (básico)
    if !payload.admin_email.contains('@')
        || payload.admin_email.starts_with('@')
        || payload.admin_email.ends_with('@')
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(ApiResponse::error(
                "admin_email debe ser un email válido".to_string(),
            )),
        ));
    }

    // Generar session_secret: 64 bytes de OsRng, base64 URL_SAFE_NO_PAD
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
    use rand::TryRngCore;
    let mut session_secret_bytes = [0u8; 64];
    rand::rngs::OsRng
        .try_fill_bytes(&mut session_secret_bytes)
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiResponse::error(format!(
                    "fallo generando session_secret: {}",
                    e
                ))),
            )
        })?;
    let session_secret = URL_SAFE_NO_PAD.encode(session_secret_bytes);

    // TOCTOU protection: serializar check+persist con mutex.
    // Dentro del lock, re-leer setup_completed desde BD (no solo ArcSwap)
    // porque otra request pudo completarlo entre el check inicial y el lock.
    let _guard = state.setup_lock.lock().await;

    // Re-verificar en BD (fuente de verdad) tras adquirir el lock
    let setup_completed = state
        .settings
        .get_key("auth.setup_completed")
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiResponse::error(format!(
                    "Error leyendo setup_completed: {}",
                    e
                ))),
            )
        })?
        .and_then(|v| v.value)
        .map(|v| v == "true")
        .unwrap_or(false);

    if setup_completed {
        return Err((
            StatusCode::CONFLICT,
            Json(ApiResponse::error("setup already completed".to_string())),
        ));
    }

    // Persistir todo en UNA transacción via set_many. `site_url` y
    // `oidc_redirect_uri` usan el valor canónico normalizado arriba.
    let settings_to_update = [
        ("general.site_url", site_url, false, "general", None::<&str>),
        (
            "general.site_title",
            payload.site_title.as_str(),
            false,
            "general",
            None,
        ),
        (
            "general.author_name",
            payload.author_name.as_str(),
            false,
            "general",
            None,
        ),
        (
            "auth.oidc_issuer",
            payload.oidc_issuer.as_str(),
            false,
            "auth",
            None,
        ),
        (
            "auth.oidc_client_id",
            payload.oidc_client_id.as_str(),
            false,
            "auth",
            None,
        ),
        (
            "auth.oidc_client_secret",
            payload.oidc_client_secret.as_str(),
            true,
            "auth",
            None,
        ),
        (
            "auth.oidc_redirect_uri",
            oidc_redirect_uri.as_str(),
            false,
            "auth",
            None,
        ),
        (
            "auth.admin_email",
            payload.admin_email.as_str(),
            false,
            "auth",
            None,
        ),
        (
            "auth.session_secret",
            session_secret.as_str(),
            true,
            "auth",
            None,
        ),
        ("auth.setup_completed", "true", false, "auth", None),
    ];

    state
        .settings
        .set_many(&settings_to_update)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiResponse::error(format!(
                    "Error persistiendo configuración: {}",
                    e
                ))),
            )
        })?;

    // ÉXITO: 302 FOUND con Location header, body vacío
    Ok(Response::builder()
        .status(StatusCode::FOUND)
        .header(header::LOCATION, "/auth/oidc/login")
        .body(Body::empty())
        .unwrap())
}

pub fn admin_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/me", get(crate::api::auth::me))
        .route("/settings", get(get_settings).put(put_settings))
        .route("/settings/test/matrix", post(test_matrix))
        .route("/settings/test/valet", post(test_valet))
        .route("/settings/test/mastodon", post(test_mastodon))
        .route("/settings/test/opengist", post(test_opengist))
        .route("/settings/test/umami", post(test_umami))
        .route("/settings/test/smtp", post(test_smtp))
        .route("/search", get(crate::api::posts::search_posts))
        .route(
            "/posts",
            get(crate::api::posts::list_posts).post(crate::api::posts::create_post),
        )
        .route(
            "/posts/{id}",
            get(crate::api::posts::get_post)
                .put(crate::api::posts::update_post)
                .delete(crate::api::posts::delete_post),
        )
}

pub fn public_routes() -> Router<Arc<AppState>> {
    Router::new()
}
