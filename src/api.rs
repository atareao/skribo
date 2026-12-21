//! Endpoints de API (públicos y admin).

use axum::{
    body::Body,
    extract::{rejection::JsonRejection, State},
    http::{header, StatusCode},
    response::{IntoResponse, Json, Response},
    routing::{delete, get, post, put},
    Router,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tracing::info;
use url::Url;

use crate::config::settings::{SettingValue, MASKED_SECRET};
use crate::error::AppResult;
use crate::web::AppState;

pub mod auth;
pub mod comments;
pub mod episodes;
pub mod media;
pub mod pages;
pub mod posts;
pub mod redirects;
pub mod series;
pub mod templates;

pub mod css_handlers {
    use super::*;
    use crate::api::auth::AdminEmail;
    use crate::error::AppError;
    use axum::extract::{Path, Query, State};
    use axum::http::header;
    use axum::Extension;
    use serde::Deserialize;

    const IMMUTABLE_CACHE: &str = "public, max-age=31536000, immutable";
    const NO_CACHE: &str = "no-cache";

    #[derive(Debug, Deserialize, Default)]
    pub struct ListParams {
        pub limit: Option<i64>,
        pub offset: Option<i64>,
    }

    #[derive(Debug, Deserialize, Default)]
    pub struct CssQuery {
        pub v: Option<String>,
        // `n` (nombre) viene en la URL versionada para cache-busting;
        // no se lee (el tema se resuelve por BD), pero debe deserializar.
        #[allow(dead_code)]
        pub n: Option<String>,
    }

    #[derive(Debug, Deserialize)]
    pub struct CreateCssPayload {
        pub name: String,
        pub css_content: String,
        pub note: Option<String>,
    }

    #[derive(Debug, Deserialize)]
    pub struct UpdateCssPayload {
        pub css_content: String,
        pub note: Option<String>,
    }

    /// Respuesta CSS (200/304) para un tema concreto.
    ///
    /// ETag: `"css-{name}-v{version}"`. `Last-Modified` se formatea como
    /// IMF-fixdate desde `updated_at` (SQLite UTC); si el valor no parsea,
    /// se omite la cabecera en vez de emitir una fecha inválida.
    /// Cache-Control: `immutable` solo si la request trae `?v=` (cache-busted);
    /// sin versionado en query → `no-cache` para evitar servir stale tras activar otro tema.
    fn css_response(
        css: crate::css::CssThemeDetail,
        headers: &axum::http::HeaderMap,
        has_version_query: bool,
    ) -> Response {
        let etag = format!("\"css-{}-v{}\"", css.name, css.version.unwrap_or(0));
        let last_modified = css
            .updated_at
            .as_ref()
            .and_then(|s| crate::css::http_date_from_sqlite(s));
        let cache_control = if has_version_query {
            IMMUTABLE_CACHE
        } else {
            NO_CACHE
        };

        let if_none_match = headers
            .get(header::IF_NONE_MATCH)
            .and_then(|v| v.to_str().ok());
        if matches!(if_none_match, Some(inm) if inm.trim() == etag) {
            let mut builder = Response::builder()
                .status(StatusCode::NOT_MODIFIED)
                .header(header::ETAG, &etag)
                .header(header::CACHE_CONTROL, cache_control);
            if let Some(lm) = &last_modified {
                builder = builder.header(header::LAST_MODIFIED, lm);
            }
            return builder
                .body(Body::empty())
                .unwrap_or_else(|_| Response::new(Body::empty()));
        }

        let mut builder = Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/css; charset=utf-8")
            .header(header::CACHE_CONTROL, cache_control)
            .header(header::ETAG, &etag);
        if let Some(lm) = &last_modified {
            builder = builder.header(header::LAST_MODIFIED, lm);
        }
        builder
            .body(Body::from(css.css_content))
            .unwrap_or_else(|_| Response::new(Body::empty()))
    }

    /// GET /api/css/active - Sirve el CSS activo.
    /// Cache-Control: immutable solo si la request trae `?v=`; sin query → no-cache.
    pub async fn get_active_css(
        State(state): State<Arc<AppState>>,
        Query(query): Query<CssQuery>,
        headers: axum::http::HeaderMap,
    ) -> AppResult<Response> {
        let has_version_query = query.v.is_some();
        match crate::css::get_active_theme(&state.db.read_pool).await? {
            Some(css) => Ok(css_response(css, &headers, has_version_query)),
            None => {
                // Fallback embebido con caché corto (300s)
                Ok(Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "text/css; charset=utf-8")
                    .header(header::CACHE_CONTROL, "public, max-age=300")
                    .body(Body::from(crate::css::FALLBACK_CSS))
                    .unwrap_or_else(|_| Response::new(Body::empty())))
            }
        }
    }

    /// GET /api/css/{name} - Sirve el CSS por nombre.
    pub async fn get_css_by_name(
        State(state): State<Arc<AppState>>,
        Query(query): Query<CssQuery>,
        headers: axum::http::HeaderMap,
        Path(name): Path<String>,
    ) -> AppResult<Response> {
        // 'active' debe resolverse antes que el parámetro (ya registrado como ruta estática)
        let has_version_query = query.v.is_some();
        let Some(css) = crate::css::get_theme_by_name(&state.db.read_pool, &name).await? else {
            return Err(AppError::NotFound(format!(
                "tema CSS no encontrado: {name}"
            )));
        };
        Ok(css_response(css, &headers, has_version_query))
    }

    /// GET /api/admin/css - Lista temas CSS paginados (espejo de templates).
    pub async fn list_css(
        State(state): State<Arc<AppState>>,
        Query(params): Query<ListParams>,
    ) -> AppResult<impl IntoResponse> {
        // Paginación efectiva: default 20 si falta/<=0 y cota MAX_LIST_LIMIT;
        // la respuesta ecoa el valor efectivo (lo servido), no el solicitado.
        let limit = crate::css::clamp_list_limit(params.limit.unwrap_or(0));
        let offset = params.offset.unwrap_or(0).max(0);
        let (items, total) = crate::css::list_themes(&state.db.read_pool, limit, offset).await?;
        Ok(Json(serde_json::json!({
            "items": items,
            "total": total,
            "limit": limit,
            "offset": offset,
        })))
    }

    /// POST /api/admin/css - Crea un tema ad-hoc nuevo (v1).
    pub async fn create_css(
        State(state): State<Arc<AppState>>,
        email: Option<Extension<AdminEmail>>,
        Json(payload): Json<CreateCssPayload>,
    ) -> AppResult<impl IntoResponse> {
        // Validar CSS antes de persistir.
        crate::css::validate_css(&payload.css_content)
            .map_err(|e| AppError::Validation(format!("CSS inválido: {e}")))?;

        let created_by = email.map(|Extension(e)| e.0);
        let version = crate::css::create_custom_theme(
            &state.db.write_pool,
            &payload.name,
            &payload.css_content,
            payload.note.as_deref(),
            created_by.as_deref(),
        )
        .await?;
        Ok((StatusCode::CREATED, Json(version)))
    }

    /// GET /api/admin/css/{name} - Detalle de un tema.
    pub async fn get_css(
        State(state): State<Arc<AppState>>,
        Path(name): Path<String>,
    ) -> AppResult<impl IntoResponse> {
        let detail = crate::css::get_theme_detail(&state.db.read_pool, &name).await?;
        Ok(Json(detail))
    }

    /// PUT /api/admin/css/{name} - Publica nueva versión del tema.
    pub async fn put_css(
        State(state): State<Arc<AppState>>,
        Path(name): Path<String>,
        email: Option<Extension<AdminEmail>>,
        Json(payload): Json<UpdateCssPayload>,
    ) -> AppResult<impl IntoResponse> {
        // Validar CSS.
        crate::css::validate_css(&payload.css_content)
            .map_err(|e| AppError::Validation(format!("CSS inválido: {e}")))?;

        let created_by = email.map(|Extension(e)| e.0);
        let version = crate::css::publish_version(
            &state.db.write_pool,
            &name,
            &payload.css_content,
            payload.note.as_deref(),
            created_by.as_deref(),
        )
        .await?;
        Ok(Json(version))
    }

    /// DELETE /api/admin/css/{name} - Borra tema ad-hoc (400 si embebido).
    pub async fn delete_css(
        State(state): State<Arc<AppState>>,
        Path(name): Path<String>,
    ) -> AppResult<impl IntoResponse> {
        crate::css::delete_custom_theme(&state.db.write_pool, &name).await?;
        Ok(Json(serde_json::json!({ "ok": true })))
    }

    /// GET /api/admin/css/{name}/versions - Historial de versiones.
    pub async fn list_css_versions(
        State(state): State<Arc<AppState>>,
        Path(name): Path<String>,
    ) -> AppResult<impl IntoResponse> {
        let items = crate::css::list_versions(&state.db.read_pool, &name).await?;
        Ok(Json(serde_json::json!({ "items": items })))
    }

    /// POST /api/admin/css/{name}/versions/{version}/restore - Publica versión histórica.
    pub async fn restore_css_version(
        State(state): State<Arc<AppState>>,
        Path((name, version_num)): Path<(String, i64)>,
        email: Option<Extension<AdminEmail>>,
    ) -> AppResult<impl IntoResponse> {
        // Leer source histórico y validarlo.
        let source = crate::css::version_source(&state.db.read_pool, &name, version_num).await?;
        crate::css::validate_css(&source).map_err(|e| {
            AppError::Validation(format!("CSS histórico no válido al restaurar: {e}"))
        })?;

        let created_by = email.map(|Extension(e)| e.0);
        let version = crate::css::publish_version(
            &state.db.write_pool,
            &name,
            &source,
            Some(&format!("restaurada desde v{version_num}")),
            created_by.as_deref(),
        )
        .await?;
        Ok(Json(version))
    }

    /// POST /api/admin/css/{name}/reset - Publica original embebido (solo embebidos).
    pub async fn reset_css(
        State(state): State<Arc<AppState>>,
        Path(name): Path<String>,
        email: Option<Extension<AdminEmail>>,
    ) -> AppResult<impl IntoResponse> {
        if !crate::css::is_embedded_theme_name(&name) {
            return Err(AppError::Validation(format!(
                "el tema ad-hoc no tiene original embebido: {name}"
            )));
        }
        let source = crate::css::embedded_theme_source(&name).unwrap_or_default();
        crate::css::validate_css(&source)
            .map_err(|e| AppError::Validation(format!("CSS original no válido: {e}")))?;

        let created_by = email.map(|Extension(e)| e.0);
        let version = crate::css::publish_version(
            &state.db.write_pool,
            &name,
            &source,
            Some("reset al original"),
            created_by.as_deref(),
        )
        .await?;
        Ok(Json(version))
    }

    /// POST /api/admin/css/{name}/activate - Activa tema (is_active=1, resto 0).
    pub async fn activate_css(
        State(state): State<Arc<AppState>>,
        Path(name): Path<String>,
    ) -> AppResult<impl IntoResponse> {
        crate::css::activate_theme(&state.db.write_pool, &name).await?;
        Ok(Json(serde_json::json!({ "ok": true, "name": name })))
    }
}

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
    let validate_positive_u32 = |v: &str| -> Result<(), String> {
        match v.parse::<u32>() {
            Ok(n) if n > 0 => Ok(()),
            _ => Err(format!("'{}' debe ser un entero mayor que 0", v)),
        }
    };
    let validate_thumbnail_widths = |v: &str| -> Result<(), String> {
        crate::media::parse_thumbnail_widths(v)
            .map(|_| ())
            .map_err(|e| format!("'{}' no es una lista válida de anchos (>0, CSV): {}", v, e))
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
    let validate_robots_txt = |v: &str| -> Result<(), String> {
        const MAX_BYTES: usize = 16 * 1024;
        if v.len() > MAX_BYTES {
            Err(format!(
                "robots.txt demasiado grande ({} bytes, máximo {})",
                v.len(),
                MAX_BYTES
            ))
        } else {
            Ok(())
        }
    };

    // Validador para string no vacío (sin validación de email).
    let validate_non_empty = |v: &str| -> Result<(), String> {
        if v.trim().is_empty() {
            Err("el valor no puede estar vacío".to_string())
        } else {
            Ok(())
        }
    };

    /// Validador estricto para contact_webhook_url: solo HTTPS, host público.
    /// Rechaza: http://, file://, localhost, 127.0.0.1, ::1, 10.x, 172.16-31.x, 192.168.x, 169.254.x, 0.0.0.0.
    fn validate_webhook_url(v: &str) -> Result<(), String> {
        let url = Url::parse(v).map_err(|_| format!("'{}' no es una URL válida", v))?;

        // Solo esquema HTTPS
        if url.scheme() != "https" {
            return Err("contact_webhook_url debe usar esquema HTTPS".to_string());
        }

        // Validar host
        if let Some(raw_host) = url.host_str() {
            // host_str() puede devolver IPv6 entre corchetes ("[::1]"): normalizar.
            let host = raw_host.trim_start_matches('[').trim_end_matches(']');
            // Si es IP literal, rechazar privadas/loopback/link-local
            if let Ok(ip) = host.parse::<std::net::IpAddr>() {
                match ip {
                    std::net::IpAddr::V4(ipv4) => {
                        if ipv4.is_loopback()
                            || ipv4.is_private()
                            || ipv4.is_link_local()
                            || ipv4.is_unspecified()
                            || ipv4.is_broadcast()
                        {
                            return Err(
                                "contact_webhook_url: host IP no puede ser loopback, privada, link-local o no especificada"
                                    .to_string(),
                            );
                        }
                    }
                    std::net::IpAddr::V6(ipv6) => {
                        let o = ipv6.octets();
                        // fe80::/10 link-local y fc00::/7 ULA
                        let is_link_local_v6 = o[0] == 0xfe && o[1] & 0xc0 == 0x80;
                        let is_ula_v6 = o[0] & 0xfe == 0xfc;
                        if ipv6.is_loopback()
                            || is_link_local_v6
                            || is_ula_v6
                            || ipv6.is_unspecified()
                        {
                            return Err(
                                "contact_webhook_url: host IP no puede ser loopback, link-local o no especificada"
                                    .to_string(),
                            );
                        }
                    }
                }
            } else if host.eq_ignore_ascii_case("localhost") {
                return Err("contact_webhook_url: host no puede ser localhost".to_string());
            }
        } else {
            return Err("contact_webhook_url: host requerido".to_string());
        }

        Ok(())
    }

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
        // Media
        SettingMeta {
            key: "media.max_size_mb",
            category: "media",
            is_secret: false,
            validator: Some(validate_positive_u32),
        },
        SettingMeta {
            key: "media.allowed_mime_types",
            category: "media",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "media.thumbnail_widths",
            category: "media",
            is_secret: false,
            validator: Some(validate_thumbnail_widths),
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
        // SEO global
        SettingMeta {
            key: "seo.robots_txt",
            category: "seo",
            is_secret: false,
            validator: Some(validate_robots_txt),
        },
        SettingMeta {
            key: "seo.google_site_verification",
            category: "seo",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "seo.bing_site_verification",
            category: "seo",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "seo.title_template",
            category: "seo",
            is_secret: false,
            validator: None,
        },
        // Correo vía API apimail
        SettingMeta {
            key: "mail.enabled",
            category: "mail",
            is_secret: false,
            validator: Some(validate_bool),
        },
        SettingMeta {
            key: "mail.api_url",
            category: "mail",
            is_secret: false,
            validator: Some(validate_url),
        },
        SettingMeta {
            key: "mail.api_key",
            category: "mail",
            is_secret: true,
            validator: None,
        },
        SettingMeta {
            key: "mail.from_email",
            category: "mail",
            is_secret: false,
            validator: Some(validate_email),
        },
        SettingMeta {
            key: "mail.from_name",
            category: "mail",
            is_secret: false,
            validator: None,
        },
        // Contacto
        SettingMeta {
            key: "contact_webhook_url",
            category: "contact",
            is_secret: false,
            validator: Some(validate_webhook_url),
        },
        SettingMeta {
            key: "contact_email_to",
            category: "contact",
            is_secret: false,
            validator: Some(validate_email),
        },
        SettingMeta {
            key: "smtp_host",
            category: "contact",
            is_secret: false,
            validator: None,
        },
        SettingMeta {
            key: "smtp_port",
            category: "contact",
            is_secret: false,
            validator: Some(validate_positive_u32),
        },
        SettingMeta {
            key: "smtp_user",
            category: "contact",
            is_secret: false,
            validator: Some(validate_non_empty),
        },
        SettingMeta {
            key: "smtp_pass",
            category: "contact",
            is_secret: true,
            validator: None,
        },
        SettingMeta {
            key: "smtp_from",
            category: "contact",
            is_secret: false,
            validator: Some(validate_email),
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

        // Media
        "media.max_size_mb" => config.media.max_size_mb.to_string(),
        "media.allowed_mime_types" => config.media.allowed_mime_types.clone(),
        "media.thumbnail_widths" => config.media.thumbnail_widths.clone(),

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

        // SEO global
        "seo.robots_txt" => config.seo.robots_txt.clone(),
        "seo.google_site_verification" => config.seo.google_site_verification.clone(),
        "seo.bing_site_verification" => config.seo.bing_site_verification.clone(),
        "seo.title_template" => config.seo.title_template.clone(),

        // Correo vía API apimail
        "mail.enabled" => config.mail.enabled.to_string(),
        "mail.api_url" => config.mail.api_url.clone(),
        "mail.api_key" => config.mail.api_key.clone(),
        "mail.from_email" => config.mail.from_email.clone(),
        "mail.from_name" => config.mail.from_name.clone(),

        // Contacto
        "contact_webhook_url" => config.contact.webhook_url.clone().unwrap_or_default(),
        "contact_email_to" => config.contact.email_to.clone().unwrap_or_default(),
        "smtp_host" => config.contact.smtp_host.clone().unwrap_or_default(),
        "smtp_port" => config
            .contact
            .smtp_port
            .map(|p| p.to_string())
            .unwrap_or_default(),
        "smtp_user" => config.contact.smtp_user.clone().unwrap_or_default(),
        "smtp_pass" => config.contact.smtp_pass.clone().unwrap_or_default(),
        "smtp_from" => config.contact.smtp_from.clone().unwrap_or_default(),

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
        // Alias: aceptar "contact.smtp_pass" como "smtp_pass" (compat con tests/spec)
        let key = if key == "contact.smtp_pass" {
            "smtp_pass".to_string()
        } else {
            key
        };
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
/// Timeout por defecto de las pruebas reales de integración HTTP.
const HTTP_TEST_TIMEOUT: Duration = std::time::Duration::from_secs(10);

/// Cliente HTTP reutilizable con timeout (10 s por defecto).
fn http_client() -> Result<reqwest::Client, reqwest::Error> {
    http_client_with_timeout(HTTP_TEST_TIMEOUT)
}

/// Cliente HTTP con timeout configurable (los tests usan timeouts cortos).
fn http_client_with_timeout(
    timeout: std::time::Duration,
) -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder().timeout(timeout).build()
}

/// Resuelve un secreto recibido en un payload de test: si es EXACTAMENTE la
/// máscara (`MASKED_SECRET`), devuelve el valor persistido en la BD según la
/// clave; en caso contrario devuelve el valor recibido tal cual.
fn resolve_secret(
    config: &crate::config::settings::RuntimeConfig,
    key: &str,
    received: &str,
) -> String {
    if received != MASKED_SECRET {
        return received.to_string();
    }
    match key {
        "matrix.access_token" => config.matrix.access_token.clone(),
        "valet.api_key" => config.valet.api_key.clone(),
        "mastodon.client_secret" => config.mastodon.client_secret.clone(),
        "mastodon.access_token" => config.mastodon.access_token.clone(),
        "opengist.api_token" => config.opengist.api_token.clone(),
        "mail.api_key" => config.mail.api_key.clone(),
        "smtp_pass" => config.contact.smtp_pass.clone().unwrap_or_default(),
        _ => String::new(),
    }
}

/// Traduce el resultado de una llamada HTTP de test a `ApiResponse`:
/// 2xx → ok; otro status → error con el status; error de red/timeout → error con el motivo.
async fn http_test_response(
    name: &str,
    result: Result<reqwest::Response, reqwest::Error>,
) -> ApiResponse {
    match result {
        Ok(resp) if resp.status().is_success() => ApiResponse::ok(),
        Ok(resp) => ApiResponse::error(format!("Test {name}: HTTP {}", resp.status())),
        Err(e) => ApiResponse::error(format!("Test {name}: {e}")),
    }
}

async fn run_test_matrix(
    client: &reqwest::Client,
    config: &crate::config::settings::RuntimeConfig,
    payload: &TestMatrixPayload,
) -> ApiResponse {
    if payload.homeserver.is_empty()
        || payload.room_id.is_empty()
        || payload.access_token.is_empty()
        || !payload.homeserver.starts_with("http")
    {
        return ApiResponse::error("Credenciales Matrix inválidas o incompletas".to_string());
    }
    let access_token = resolve_secret(config, "matrix.access_token", &payload.access_token);
    if access_token.is_empty() {
        return ApiResponse::error("Credenciales Matrix inválidas o incompletas".to_string());
    }
    let mut url = match reqwest::Url::parse(payload.homeserver.trim_end_matches('/')) {
        Ok(url) => url,
        Err(e) => return ApiResponse::error(format!("Test Matrix: homeserver inválido: {e}")),
    };
    {
        let mut segments = match url.path_segments_mut() {
            Ok(segments) => segments,
            Err(()) => {
                return ApiResponse::error(
                    "Test Matrix: homeserver inválido: sin segmentos de path".to_string(),
                );
            }
        };
        segments.extend([
            "_matrix",
            "client",
            "v3",
            "rooms",
            &payload.room_id,
            "send",
            "m.room.message",
        ]);
    }
    let result = client
        .post(url)
        .bearer_auth(&access_token)
        .json(&serde_json::json!({ "msgtype": "m.text", "body": "Test desde Skribo" }))
        .send()
        .await;
    http_test_response("Matrix", result).await
}

/// POST /api/admin/settings/test/matrix - Prueba conexión Matrix REAL con timeout
async fn test_matrix(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<TestMatrixPayload>,
) -> Json<ApiResponse> {
    match http_client() {
        Ok(client) => Json(run_test_matrix(&client, &state.settings.get(), &payload).await),
        Err(e) => Json(ApiResponse::error(format!("Test Matrix: {e}"))),
    }
}

async fn run_test_valet(
    client: &reqwest::Client,
    config: &crate::config::settings::RuntimeConfig,
    payload: &TestValetPayload,
) -> ApiResponse {
    if payload.endpoint.is_empty()
        || payload.api_key.is_empty()
        || !payload.endpoint.starts_with("http")
    {
        return ApiResponse::error("Credenciales Valet inválidas o incompletas".to_string());
    }
    let api_key = resolve_secret(config, "valet.api_key", &payload.api_key);
    if api_key.is_empty() {
        return ApiResponse::error("Credenciales Valet inválidas o incompletas".to_string());
    }
    // Supuesto: el `endpoint` configurado acepta un POST con
    // `Authorization: Bearer <api_key>` (sin path ni body adicionales).
    let result = client
        .post(&payload.endpoint)
        .bearer_auth(&api_key)
        .send()
        .await;
    http_test_response("Valet", result).await
}

/// POST /api/admin/settings/test/valet - Prueba conexión Valet REAL con timeout
async fn test_valet(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<TestValetPayload>,
) -> Json<ApiResponse> {
    match http_client() {
        Ok(client) => Json(run_test_valet(&client, &state.settings.get(), &payload).await),
        Err(e) => Json(ApiResponse::error(format!("Test Valet: {e}"))),
    }
}

async fn run_test_mastodon(
    client: &reqwest::Client,
    config: &crate::config::settings::RuntimeConfig,
    payload: &TestMastodonPayload,
) -> ApiResponse {
    if payload.instance_url.is_empty()
        || payload.client_id.is_empty()
        || payload.client_secret.is_empty()
        || payload.access_token.is_empty()
        || !payload.instance_url.starts_with("http")
    {
        return ApiResponse::error("Credenciales Mastodon inválidas o incompletas".to_string());
    }
    let client_secret = resolve_secret(config, "mastodon.client_secret", &payload.client_secret);
    let access_token = resolve_secret(config, "mastodon.access_token", &payload.access_token);
    if client_secret.is_empty() || access_token.is_empty() {
        return ApiResponse::error("Credenciales Mastodon inválidas o incompletas".to_string());
    }
    let url = format!(
        "{}/api/v1/accounts/verify_credentials",
        payload.instance_url.trim_end_matches('/')
    );
    let result = client.get(&url).bearer_auth(&access_token).send().await;
    http_test_response("Mastodon", result).await
}

/// POST /api/admin/settings/test/mastodon - Prueba conexión Mastodon REAL con timeout
async fn test_mastodon(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<TestMastodonPayload>,
) -> Json<ApiResponse> {
    match http_client() {
        Ok(client) => Json(run_test_mastodon(&client, &state.settings.get(), &payload).await),
        Err(e) => Json(ApiResponse::error(format!("Test Mastodon: {e}"))),
    }
}

async fn run_test_opengist(
    client: &reqwest::Client,
    config: &crate::config::settings::RuntimeConfig,
    payload: &TestOpenGistPayload,
) -> ApiResponse {
    if payload.instance_url.is_empty()
        || payload.api_token.is_empty()
        || !payload.instance_url.starts_with("http")
    {
        return ApiResponse::error("Credenciales OpenGist inválidas o incompletas".to_string());
    }
    let api_token = resolve_secret(config, "opengist.api_token", &payload.api_token);
    if api_token.is_empty() {
        return ApiResponse::error("Credenciales OpenGist inválidas o incompletas".to_string());
    }
    let url = format!(
        "{}/api/v1/gists",
        payload.instance_url.trim_end_matches('/')
    );
    let result = client.get(&url).bearer_auth(&api_token).send().await;
    http_test_response("OpenGist", result).await
}

/// POST /api/admin/settings/test/opengist - Prueba conexión OpenGist REAL con timeout
async fn test_opengist(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<TestOpenGistPayload>,
) -> Json<ApiResponse> {
    match http_client() {
        Ok(client) => Json(run_test_opengist(&client, &state.settings.get(), &payload).await),
        Err(e) => Json(ApiResponse::error(format!("Test OpenGist: {e}"))),
    }
}

async fn run_test_umami(
    client: &reqwest::Client,
    _config: &crate::config::settings::RuntimeConfig,
    payload: &TestUmamiPayload,
) -> ApiResponse {
    if payload.script_url.is_empty()
        || payload.website_id.is_empty()
        || !payload.script_url.starts_with("http")
    {
        return ApiResponse::error("Credenciales Umami inválidas o incompletas".to_string());
    }
    // Sin secreto en el payload: comprobar alcanzabilidad del script (2xx).
    let result = client.get(&payload.script_url).send().await;
    http_test_response("Umami", result).await
}

/// POST /api/admin/settings/test/umami - Prueba conexión Umami REAL con timeout
async fn test_umami(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<TestUmamiPayload>,
) -> Json<ApiResponse> {
    match http_client() {
        Ok(client) => Json(run_test_umami(&client, &state.settings.get(), &payload).await),
        Err(e) => Json(ApiResponse::error(format!("Test Umami: {e}"))),
    }
}

/// Payload para test de correo vía API apimail
#[derive(Deserialize)]
struct TestMailPayload {
    api_url: String,
    api_key: String,
}

async fn run_test_mail(
    client: &reqwest::Client,
    config: &crate::config::settings::RuntimeConfig,
    payload: &TestMailPayload,
) -> ApiResponse {
    if payload.api_url.is_empty()
        || payload.api_key.is_empty()
        || !payload.api_url.starts_with("http")
    {
        return ApiResponse::error("Credenciales de correo inválidas o incompletas".to_string());
    }
    let api_key = resolve_secret(config, "mail.api_key", &payload.api_key);
    if api_key.is_empty() {
        return ApiResponse::error("Credenciales de correo inválidas o incompletas".to_string());
    }
    let url = format!("{}/api/whoami", payload.api_url.trim_end_matches('/'));
    let result = client.get(&url).bearer_auth(&api_key).send().await;
    http_test_response("Mail", result).await
}

/// POST /api/admin/settings/test/mail - Prueba la API apimail REAL con timeout
async fn test_mail(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<TestMailPayload>,
) -> Json<ApiResponse> {
    match http_client() {
        Ok(client) => Json(run_test_mail(&client, &state.settings.get(), &payload).await),
        Err(e) => Json(ApiResponse::error(format!("Test Mail: {e}"))),
    }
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
        .route("/settings/test/mail", post(test_mail))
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
        .route(
            "/redirects",
            get(crate::api::redirects::list_redirects).post(crate::api::redirects::create_redirect),
        )
        .route(
            "/redirects/{id}",
            get(crate::api::redirects::get_redirect)
                .put(crate::api::redirects::update_redirect)
                .delete(crate::api::redirects::delete_redirect),
        )
        .route(
            "/media",
            // El 2 MiB por defecto de axum bloquearía subidas válidas según
            // media.max_size_mb; se desactiva SOLO aquí y el handler aplica
            // su propio límite incremental (413 PayloadTooLarge).
            get(crate::api::media::list_media)
                .post(crate::api::media::upload_media)
                .layer(axum::extract::DefaultBodyLimit::disable()),
        )
        .route(
            "/templates",
            get(crate::api::templates::list_templates).post(crate::api::templates::create_template),
        )
        .route(
            "/templates/{name}",
            get(crate::api::templates::get_template)
                .put(crate::api::templates::put_template)
                .delete(crate::api::templates::delete_template),
        )
        .route(
            "/templates/{name}/preview",
            post(crate::api::templates::preview_template),
        )
        .route(
            "/templates/{name}/versions",
            get(crate::api::templates::list_versions),
        )
        .route(
            "/templates/{name}/versions/{version}/restore",
            post(crate::api::templates::restore_version),
        )
        .route(
            "/templates/{name}/reset",
            post(crate::api::templates::reset_template),
        )
        .route(
            "/media/{id}",
            get(crate::api::media::get_media)
                .patch(crate::api::media::update_media)
                .delete(crate::api::media::delete_media),
        )
        .route(
            "/comments",
            get(crate::api::comments::list_comments_handler),
        )
        .route(
            "/comments/{id}/approve",
            put(crate::api::comments::approve_comment_handler),
        )
        .route(
            "/comments/{id}/spam",
            put(crate::api::comments::spam_comment_handler),
        )
        .route(
            "/comments/{id}/reply",
            post(crate::api::comments::reply_comment_handler),
        )
        .route(
            "/comments/{id}",
            delete(crate::api::comments::delete_comment_handler),
        )
        .route(
            "/series",
            get(crate::api::series::list_series).post(crate::api::series::create_series),
        )
        .route("/series/reorder", post(crate::api::series::reorder_series))
        .route(
            "/series/{series_id}/episodes",
            get(crate::api::episodes::list_episodes).post(crate::api::episodes::create_episode),
        )
        .route(
            "/series/{id}",
            get(crate::api::series::get_series)
                .put(crate::api::series::update_series)
                .delete(crate::api::series::delete_series),
        )
        .route(
            "/episodes/reorder",
            post(crate::api::episodes::reorder_episodes),
        )
        .route(
            "/episodes/{id}/publish",
            post(crate::api::episodes::publish_episode),
        )
        .route(
            "/episodes/{id}",
            get(crate::api::episodes::get_episode)
                .put(crate::api::episodes::update_episode)
                .delete(crate::api::episodes::delete_episode),
        )
        .route(
            "/pages",
            get(crate::api::pages::list_pages).post(crate::api::pages::create_page),
        )
        .route(
            "/pages/{id}",
            get(crate::api::pages::get_page)
                .put(crate::api::pages::update_page)
                .delete(crate::api::pages::delete_page),
        )
        .route(
            "/css",
            get(css_handlers::list_css).post(css_handlers::create_css),
        )
        .route(
            "/css/{name}",
            get(css_handlers::get_css)
                .put(css_handlers::put_css)
                .delete(css_handlers::delete_css),
        )
        .route("/css/{name}/versions", get(css_handlers::list_css_versions))
        .route(
            "/css/{name}/versions/{version}/restore",
            post(css_handlers::restore_css_version),
        )
        .route("/css/{name}/reset", post(css_handlers::reset_css))
        .route("/css/{name}/activate", post(css_handlers::activate_css))
}

pub fn public_routes() -> Router<Arc<AppState>> {
    Router::new()
        .route("/css/active", get(css_handlers::get_active_css))
        .route("/css/{name}", get(css_handlers::get_css_by_name))
}

#[cfg(test)]
mod settings_test_integrations_tests {
    use super::*;
    use crate::config::settings::RuntimeConfig;
    use axum::http::{header::AUTHORIZATION, HeaderMap};
    use std::time::Duration;

    type StubState = (StatusCode, Duration, Option<String>);

    async fn stub_handler(
        State((status, delay, expected_auth)): State<StubState>,
        headers: HeaderMap,
    ) -> StatusCode {
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        if let Some(expected) = expected_auth {
            let auth = headers
                .get(AUTHORIZATION)
                .and_then(|v| v.to_str().ok())
                .unwrap_or("");
            if auth != format!("Bearer {expected}") {
                return StatusCode::UNAUTHORIZED;
            }
        }
        status
    }

    /// Levanta un servidor axum local efímero (127.0.0.1:0); sin red externa.
    async fn spawn_stub_server(
        status: StatusCode,
        delay: Duration,
        expected_auth: Option<&str>,
    ) -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind stub server");
        let addr = listener.local_addr().expect("local addr");
        let app = Router::new().fallback(stub_handler).with_state((
            status,
            delay,
            expected_auth.map(str::to_string),
        ));
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("stub server");
        });
        format!("http://{addr}")
    }

    fn client(timeout: Duration) -> reqwest::Client {
        http_client_with_timeout(timeout).expect("http client")
    }

    type CapturedPath = std::sync::Arc<std::sync::Mutex<Option<String>>>;

    async fn capture_path_handler(
        State(slot): State<CapturedPath>,
        uri: axum::http::Uri,
    ) -> StatusCode {
        *slot.lock().expect("mutex poisoned") = Some(uri.path().to_string());
        StatusCode::OK
    }

    #[test]
    fn settings_test_resolve_secret_keeps_non_masked_value() {
        let mut config = RuntimeConfig::default();
        config.mail.api_key = "persisted".to_string();
        assert_eq!(resolve_secret(&config, "mail.api_key", "typed"), "typed");
        assert_eq!(
            resolve_secret(&config, "mail.api_key", MASKED_SECRET),
            "persisted"
        );
    }

    #[tokio::test]
    async fn settings_test_matrix_success_on_2xx() {
        let base = spawn_stub_server(StatusCode::OK, Duration::ZERO, Some("tok")).await;
        let payload = TestMatrixPayload {
            homeserver: base,
            room_id: "!room:test".to_string(),
            access_token: "tok".to_string(),
        };
        let resp = run_test_matrix(
            &client(Duration::from_secs(5)),
            &RuntimeConfig::default(),
            &payload,
        )
        .await;
        assert!(resp.ok, "error: {:?}", resp.error);
    }

    #[tokio::test]
    async fn settings_test_matrix_room_id_is_percent_encoded_as_single_segment() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind stub server");
        let addr = listener.local_addr().expect("local addr");
        let slot: CapturedPath = std::sync::Arc::new(std::sync::Mutex::new(None));
        let app = Router::new()
            .fallback(capture_path_handler)
            .with_state(slot.clone());
        tokio::spawn(async move {
            axum::serve(listener, app).await.expect("stub server");
        });
        let payload = TestMatrixPayload {
            // Trailing slash: debe normalizarse sin generar "//".
            homeserver: format!("http://{addr}/"),
            // Espacio, `/`, `?` y `#` deben viajar percent-encoded como un
            // único segmento; `!` y `:` se preservan intactos.
            room_id: "!a b/c?d#e:server".to_string(),
            access_token: "tok".to_string(),
        };
        let resp = run_test_matrix(
            &client(Duration::from_secs(5)),
            &RuntimeConfig::default(),
            &payload,
        )
        .await;
        assert!(resp.ok, "error: {:?}", resp.error);
        let path = slot
            .lock()
            .expect("mutex poisoned")
            .clone()
            .expect("stub recibió petición");
        assert_eq!(
            path,
            "/_matrix/client/v3/rooms/!a%20b%2Fc%3Fd%23e:server/send/m.room.message"
        );
    }

    #[tokio::test]
    async fn settings_test_matrix_http_error_on_5xx() {
        let base = spawn_stub_server(StatusCode::INTERNAL_SERVER_ERROR, Duration::ZERO, None).await;
        let payload = TestMatrixPayload {
            homeserver: base,
            room_id: "room".to_string(),
            access_token: "tok".to_string(),
        };
        let resp = run_test_matrix(
            &client(Duration::from_secs(5)),
            &RuntimeConfig::default(),
            &payload,
        )
        .await;
        assert!(!resp.ok);
        assert!(resp.error.expect("error msg").contains("500"));
    }

    #[tokio::test]
    async fn settings_test_valet_mastodon_opengist_umami_success_on_2xx() {
        let base = spawn_stub_server(StatusCode::OK, Duration::ZERO, None).await;
        let config = RuntimeConfig::default();
        let c = client(Duration::from_secs(5));

        let valet = run_test_valet(
            &c,
            &config,
            &TestValetPayload {
                endpoint: base.clone(),
                api_key: "k".to_string(),
            },
        )
        .await;
        assert!(valet.ok, "valet: {:?}", valet.error);

        let mastodon = run_test_mastodon(
            &c,
            &config,
            &TestMastodonPayload {
                instance_url: base.clone(),
                client_id: "cid".to_string(),
                client_secret: "cs".to_string(),
                access_token: "tok".to_string(),
            },
        )
        .await;
        assert!(mastodon.ok, "mastodon: {:?}", mastodon.error);

        let opengist = run_test_opengist(
            &c,
            &config,
            &TestOpenGistPayload {
                instance_url: base.clone(),
                api_token: "tok".to_string(),
            },
        )
        .await;
        assert!(opengist.ok, "opengist: {:?}", opengist.error);

        let umami = run_test_umami(
            &c,
            &config,
            &TestUmamiPayload {
                script_url: base,
                website_id: "wid".to_string(),
            },
        )
        .await;
        assert!(umami.ok, "umami: {:?}", umami.error);
    }

    #[tokio::test]
    async fn settings_test_opengist_masked_token_uses_persisted_secret() {
        let base = spawn_stub_server(StatusCode::OK, Duration::ZERO, Some("real-token")).await;
        let mut config = RuntimeConfig::default();
        config.opengist.api_token = "real-token".to_string();
        let payload = TestOpenGistPayload {
            instance_url: base,
            api_token: MASKED_SECRET.to_string(),
        };
        let resp = run_test_opengist(&client(Duration::from_secs(5)), &config, &payload).await;
        assert!(resp.ok, "error: {:?}", resp.error);
    }

    #[tokio::test]
    async fn settings_test_timeout_is_reported_as_error() {
        let base = spawn_stub_server(StatusCode::OK, Duration::from_secs(5), None).await;
        let payload = TestUmamiPayload {
            script_url: base,
            website_id: "wid".to_string(),
        };
        let resp = run_test_umami(
            &client(Duration::from_millis(100)),
            &RuntimeConfig::default(),
            &payload,
        )
        .await;
        assert!(!resp.ok);
        assert!(resp.error.is_some_and(|e| !e.is_empty()));
    }

    #[tokio::test]
    async fn settings_test_validation_rejects_empty_credentials_without_network() {
        let payload = TestMatrixPayload {
            homeserver: String::new(),
            room_id: String::new(),
            access_token: String::new(),
        };
        let resp = run_test_matrix(
            &client(Duration::from_secs(5)),
            &RuntimeConfig::default(),
            &payload,
        )
        .await;
        assert!(!resp.ok);
    }

    #[tokio::test]
    async fn settings_test_mail_success_on_2xx() {
        let base = spawn_stub_server(StatusCode::OK, Duration::ZERO, Some("key-123")).await;
        let payload = TestMailPayload {
            api_url: base,
            api_key: "key-123".to_string(),
        };
        let resp = run_test_mail(
            &client(Duration::from_secs(5)),
            &RuntimeConfig::default(),
            &payload,
        )
        .await;
        assert!(resp.ok, "error: {:?}", resp.error);
    }

    #[tokio::test]
    async fn settings_test_mail_http_error_on_401() {
        let base = spawn_stub_server(StatusCode::UNAUTHORIZED, Duration::ZERO, None).await;
        let payload = TestMailPayload {
            api_url: base,
            api_key: "bad-key".to_string(),
        };
        let resp = run_test_mail(
            &client(Duration::from_secs(5)),
            &RuntimeConfig::default(),
            &payload,
        )
        .await;
        assert!(!resp.ok);
        assert!(resp.error.expect("error msg").contains("401"));
    }

    #[tokio::test]
    async fn settings_test_mail_timeout_is_reported_as_error() {
        let base = spawn_stub_server(StatusCode::OK, Duration::from_secs(5), None).await;
        let payload = TestMailPayload {
            api_url: base,
            api_key: "key-123".to_string(),
        };
        let resp = run_test_mail(
            &client(Duration::from_millis(100)),
            &RuntimeConfig::default(),
            &payload,
        )
        .await;
        assert!(!resp.ok);
        assert!(resp.error.is_some_and(|e| !e.is_empty()));
    }

    #[tokio::test]
    async fn settings_test_mail_masked_api_key_uses_persisted_secret() {
        let base = spawn_stub_server(StatusCode::OK, Duration::ZERO, Some("persisted-key")).await;
        let mut config = RuntimeConfig::default();
        config.mail.api_key = "persisted-key".to_string();
        let payload = TestMailPayload {
            api_url: base,
            api_key: MASKED_SECRET.to_string(),
        };
        let resp = run_test_mail(&client(Duration::from_secs(5)), &config, &payload).await;
        assert!(resp.ok, "error: {:?}", resp.error);
    }
}
