//! Página de contacto: formulario público, validación, rate-limiting y envío.
//!
//! - GET /contacto/ → renderiza formulario con honeypot oculto
//! - POST /contacto/ → valida, rate-limita (5/hr por IP hash), envía (webhook > SMTP > 500)
//! - Honeypot lleno → éxito silencioso (303), sin rate-limit, sin envío
//! - ?sent=1 → muestra alerta de éxito

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::{
    extract::{ConnectInfo, Form, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Redirect, Response},
    routing::get,
    Router,
};
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tracing::{error, info, warn};
use url::Url;
use validator::Validate;

use crate::config::settings::ContactSettings;
use crate::public::templates::render_template;
use crate::web::AppState;
use serde_json::json;

/// Puerto SMTP por defecto (STARTTLS estándar).
const DEFAULT_SMTP_PORT: u16 = 587;

/// Formulario de contacto recibido del usuario
#[derive(Debug, Deserialize, Validate)]
pub struct ContactForm {
    #[validate(length(
        min = 1,
        max = 100,
        message = "El nombre es obligatorio (máx. 100 caracteres)"
    ))]
    pub name: String,

    #[validate(email(message = "Email inválido"))]
    #[validate(length(max = 254, message = "Email demasiado largo"))]
    pub email: String,

    #[validate(length(
        min = 1,
        max = 200,
        message = "El asunto es obligatorio (máx. 200 caracteres)"
    ))]
    pub subject: String,

    #[validate(length(
        min = 10,
        max = 5000,
        message = "El mensaje debe tener entre 10 y 5000 caracteres"
    ))]
    pub message: String,

    /// Honeypot: debe venir vacío. Si tiene contenido → spam silencioso.
    #[validate(length(max = 200, message = "Honeypot demasiado largo"))]
    pub website: String,
}

/// Query params para GET /contacto/
#[derive(Debug, Deserialize)]
pub struct ContactQuery {
    pub sent: Option<String>,
    pub error: Option<String>,
}

/// Respuesta JSON para errores de validación (cuando se usa fetch)
#[derive(Serialize)]
struct ContactErrorResponse {
    ok: bool,
    errors: HashMap<String, String>,
}

/// Trait para enviar notificaciones de contacto (testable, swappable)
#[async_trait::async_trait]
pub trait ContactSender: Send + Sync + 'static {
    /// Envía el formulario de contacto. Devuelve Ok(()) si se envió (o se intentó),
    /// Err si la configuración no está disponible.
    async fn send(
        &self,
        form: &ContactForm,
        ip_hash: &str,
        config: &ContactSettings,
    ) -> Result<(), ContactSendError>;
}

/// Errores al enviar contacto
#[derive(Debug, thiserror::Error)]
pub enum ContactSendError {
    #[error("No hay configuración de contacto (ni webhook ni SMTP)")]
    NotConfigured,
    #[error("Error enviando por webhook: {0}")]
    Webhook(String),
    #[error("Error enviando por SMTP: {0}")]
    Smtp(String),
}

use std::sync::atomic::{AtomicU64, Ordering};

/// Rate limiter simple en memoria: 5 requests/hora por IP hash
#[derive(Clone)]
pub struct ContactRateLimiter {
    inner: Arc<DashMap<String, Vec<Instant>>>,
    max_per_hour: usize,
    window: Duration,
    /// Timestamp (epoch millis) del último purge global. 0 = nunca.
    last_purge_ms: Arc<AtomicU64>,
}

impl ContactRateLimiter {
    pub fn new(max_per_hour: usize) -> Self {
        Self {
            inner: Arc::new(DashMap::new()),
            max_per_hour,
            window: Duration::from_secs(3600),
            last_purge_ms: Arc::new(AtomicU64::new(0)),
        }
    }

    /// Intenta registrar un intento. Devuelve true si dentro del límite,
    /// false si excede el límite (rate limited).
    pub fn try_acquire(&self, ip_hash: &str) -> bool {
        let now = Instant::now();
        // El lock del shard DEBE liberarse antes del purge global: hacer
        // inner.retain() con la entrada bloqueada dead-lockea el DashMap.
        let allowed = {
            let mut entry = self.inner.entry(ip_hash.to_string()).or_default();
            // Limpiar entradas antiguas (> 1 hora) para esta IP
            entry.retain(|t| now.duration_since(*t) < self.window);
            if entry.len() >= self.max_per_hour {
                false
            } else {
                entry.push(now);
                true
            }
        };
        if allowed {
            // Throttled global purge: máx. cada 60 segundos
            self.maybe_purge_expired(now);
        }
        allowed
    }

    /// Purga global de entradas expiradas (throttled a 60s).
    fn maybe_purge_expired(&self, now: Instant) {
        const PURGE_INTERVAL_MS: u64 = 60_000; // 60 segundos
                                               // Usamos un timestamp absoluto basado en SystemTime para el throttle
        let now_system = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;

        let last = self.last_purge_ms.load(Ordering::Relaxed);
        if now_system.saturating_sub(last) >= PURGE_INTERVAL_MS {
            // Intentar actualizar atómicamente (compare-and-swap)
            if self
                .last_purge_ms
                .compare_exchange(last, now_system, Ordering::Relaxed, Ordering::Relaxed)
                .is_ok()
            {
                self.purge_expired_inner(now);
            }
        }
    }

    /// Purga real de entradas vacías/expiradas.
    fn purge_expired_inner(&self, now: Instant) {
        self.inner.retain(|_, timestamps| {
            timestamps.retain(|t| now.duration_since(*t) < self.window);
            !timestamps.is_empty()
        });
    }

    /// Fuerza purge global (para tests / mantenimiento).
    /// API de tests/observabilidad (el bin no la llama directamente).
    #[allow(dead_code)]
    pub fn force_purge_expired(&self) {
        let now = Instant::now();
        self.purge_expired_inner(now);
    }

    /// Devuelve el número de IPs trackeadas (para tests / observabilidad).
    /// API de tests/observabilidad (el bin no la llama directamente).
    #[allow(dead_code)]
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// Devuelve true si el mapa está vacío.
    /// API de tests/observabilidad (el bin no la llama directamente).
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

/// Extrae IP del cliente respetando TRUST_PROXY (igual que en handlers.rs)
fn client_ip(headers: &HeaderMap, connect: Option<SocketAddr>, trust_proxy: bool) -> String {
    if trust_proxy {
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first) = xff.split(',').next() {
                let ip = first.trim();
                if !ip.is_empty() {
                    return ip.to_string();
                }
            }
        }
        if let Some(rip) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
            let ip = rip.trim();
            if !ip.is_empty() {
                return ip.to_string();
            }
        }
    }
    connect
        .map(|addr| addr.ip().to_string())
        .unwrap_or_else(|| "0.0.0.0".to_string())
}

/// Calcula SHA256 hex de la IP (para no almacenar IPs reales)
fn ip_hash(ip: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(ip.as_bytes());
    hex::encode(hasher.finalize())
}

/// Implementación: Webhook sender
pub struct WebhookSender {
    client: reqwest::Client,
}

impl WebhookSender {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }
}

impl Default for WebhookSender {
    fn default() -> Self {
        Self::new()
    }
}

/// Valida URL de webhook en runtime (defensa en profundidad): solo HTTPS, host público.
pub fn validate_webhook_url_runtime(url: &str) -> Result<(), ContactSendError> {
    let parsed = Url::parse(url)
        .map_err(|_| ContactSendError::Webhook("URL de webhook inválida".to_string()))?;

    if parsed.scheme() != "https" {
        return Err(ContactSendError::Webhook(
            "Webhook debe usar HTTPS".to_string(),
        ));
    }

    if let Some(raw_host) = parsed.host_str() {
        // host_str() puede devolver IPv6 entre corchetes ("[::1]"): normalizar.
        let host = raw_host.trim_start_matches('[').trim_end_matches(']');
        if let Ok(ip) = host.parse::<std::net::IpAddr>() {
            match ip {
                std::net::IpAddr::V4(ipv4) => {
                    if ipv4.is_loopback()
                        || ipv4.is_private()
                        || ipv4.is_link_local()
                        || ipv4.is_unspecified()
                        || ipv4.is_broadcast()
                    {
                        return Err(ContactSendError::Webhook(
                            "Host IP no permitido (loopback/privada/link-local)".to_string(),
                        ));
                    }
                }
                std::net::IpAddr::V6(ipv6) => {
                    let o = ipv6.octets();
                    // fe80::/10 link-local y fc00::/7 ULA (equivalente IPv6 a "privada")
                    let is_link_local_v6 = o[0] == 0xfe && o[1] & 0xc0 == 0x80;
                    let is_ula_v6 = o[0] & 0xfe == 0xfc;
                    if ipv6.is_loopback() || is_link_local_v6 || is_ula_v6 || ipv6.is_unspecified()
                    {
                        return Err(ContactSendError::Webhook(
                            "Host IP no permitido (loopback/link-local)".to_string(),
                        ));
                    }
                }
            }
        } else if host.eq_ignore_ascii_case("localhost") {
            return Err(ContactSendError::Webhook(
                "Host 'localhost' no permitido".to_string(),
            ));
        }
    } else {
        return Err(ContactSendError::Webhook("Host requerido".to_string()));
    }

    Ok(())
}

#[async_trait::async_trait]
impl ContactSender for WebhookSender {
    async fn send(
        &self,
        form: &ContactForm,
        ip_hash: &str,
        config: &ContactSettings,
    ) -> Result<(), ContactSendError> {
        let webhook_url = config
            .webhook_url
            .as_deref()
            .ok_or(ContactSendError::NotConfigured)?;

        // Defensa en profundidad: re-validar antes del POST
        validate_webhook_url_runtime(webhook_url)?;

        let payload = serde_json::json!({
            "name": form.name,
            "email": form.email,
            "subject": form.subject,
            "message": form.message,
            "ip_hash": ip_hash,
        });

        let resp = self
            .client
            .post(webhook_url)
            .json(&payload)
            .send()
            .await
            .map_err(|e| ContactSendError::Webhook(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ContactSendError::Webhook(format!("HTTP {}", resp.status())));
        }

        Ok(())
    }
}

/// Implementación: SMTP sender (usa lettre)
pub struct SmtpSender;

impl SmtpSender {
    pub fn new() -> Self {
        Self
    }
}

impl Default for SmtpSender {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl ContactSender for SmtpSender {
    async fn send(
        &self,
        form: &ContactForm,
        _ip_hash: &str,
        config: &ContactSettings,
    ) -> Result<(), ContactSendError> {
        let host = config
            .smtp_host
            .as_deref()
            .ok_or(ContactSendError::NotConfigured)?;
        let port = config.smtp_port.unwrap_or(DEFAULT_SMTP_PORT);
        let user = config
            .smtp_user
            .as_deref()
            .ok_or(ContactSendError::NotConfigured)?;
        let pass = config
            .smtp_pass
            .as_deref()
            .ok_or(ContactSendError::NotConfigured)?;
        let from = config
            .smtp_from
            .as_deref()
            .ok_or(ContactSendError::NotConfigured)?;
        let to = config
            .email_to
            .as_deref()
            .ok_or(ContactSendError::NotConfigured)?;

        use lettre::{
            message::{header::ContentType, Mailbox, Message},
            transport::smtp::authentication::Credentials,
            AsyncSmtpTransport, AsyncTransport, Tokio1Executor,
        };

        let email: Mailbox = from
            .parse()
            .map_err(|e| ContactSendError::Smtp(format!("from_email inválido: {}", e)))?;
        let to_mailbox: Mailbox = to
            .parse()
            .map_err(|e| ContactSendError::Smtp(format!("to_email inválido: {}", e)))?;

        let message = Message::builder()
            .from(email)
            .to(to_mailbox)
            .subject(format!("[Contacto] {}", form.subject))
            .header(ContentType::TEXT_PLAIN)
            .body(format!(
                "Nombre: {}\nEmail: {}\n\n{}",
                form.name, form.email, form.message
            ))
            .map_err(|e| ContactSendError::Smtp(format!("Error construyendo email: {}", e)))?;

        let creds = Credentials::new(user.to_string(), pass.to_string());

        let mailer: AsyncSmtpTransport<Tokio1Executor> =
            AsyncSmtpTransport::<Tokio1Executor>::relay(host)
                .map_err(|e| ContactSendError::Smtp(format!("Error conectando SMTP: {}", e)))?
                .port(port)
                .credentials(creds)
                .build();

        mailer
            .send(message)
            .await
            .map_err(|e| ContactSendError::Smtp(format!("Error enviando email: {}", e)))?;

        Ok(())
    }
}

/// Fábrica que elige el sender según configuración (webhook > SMTP > error)
fn build_sender(config: &ContactSettings) -> Arc<dyn ContactSender> {
    if config.webhook_url.is_some() {
        Arc::new(WebhookSender::new())
    } else if config.smtp_host.is_some() {
        Arc::new(SmtpSender::new())
    } else {
        // No configurado: se manejará en el handler devolviendo 500
        Arc::new(NoSender)
    }
}

/// Sender nulo para cuando no hay config (devuelve error NotConfigured)
struct NoSender;

impl Default for NoSender {
    fn default() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl ContactSender for NoSender {
    async fn send(
        &self,
        _form: &ContactForm,
        _ip_hash: &str,
        _config: &ContactSettings,
    ) -> Result<(), ContactSendError> {
        Err(ContactSendError::NotConfigured)
    }
}

/// GET /contacto/ — Renderiza formulario
pub async fn contact_get(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ContactQuery>,
    MaybeConnectInfo(connect_addr): MaybeConnectInfo,
    headers: HeaderMap,
) -> Response {
    let config = state.settings.get();
    let show_success = query.sent.as_deref() == Some("1");
    let show_error = query.error.as_deref() == Some("validation");

    let trust_proxy = state.config.trust_proxy;
    let _ip = client_ip(&headers, connect_addr, trust_proxy);

    let ctx = json!({
        "full_title": "Contacto",
        "meta_description": "Envíanos un mensaje",
        "canonical": format!("{}/contacto/", config.general.site_url.trim_end_matches('/')),
        "og_title": "Contacto",
        "og_description": "Envíanos un mensaje",
        "og_type": "website",
        "og_image": "",
        "show_success": show_success,
        "show_error": show_error,
    });

    match render_template(&state.templates.get(), "contact.html", &ctx) {
        Ok(html) => Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "text/html; charset=utf-8")
            .body(axum::body::Body::from(html))
            .unwrap(),
        Err(e) => {
            error!(error = %e, "Error renderizando plantilla de contacto");
            Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(axum::body::Body::from("Error interno"))
                .unwrap()
        }
    }
}

/// POST /contacto/ — Procesa formulario
pub async fn contact_post(
    State(state): State<Arc<AppState>>,
    MaybeConnectInfo(connect_addr): MaybeConnectInfo,
    headers: HeaderMap,
    Form(form): Form<ContactForm>,
) -> Response {
    let config = state.settings.get();
    let contact_cfg = &config.contact;

    let trust_proxy = state.config.trust_proxy;
    let ip = client_ip(&headers, connect_addr, trust_proxy);
    let ip_hash_str = ip_hash(&ip);

    // 1. Honeypot check: si website tiene contenido → éxito silencioso, sin rate-limit, sin envío
    if !form.website.trim().is_empty() {
        info!(ip_hash = %ip_hash_str, "Honeypot detectado, éxito silencioso");
        return Redirect::to("/contacto/?sent=1").into_response();
    }

    // 2. Validación con validator
    if let Err(validation_errors) = form.validate() {
        let mut errors = HashMap::new();
        for (field, err) in validation_errors.field_errors() {
            if let Some(first) = err.first() {
                errors.insert(
                    field.to_string(),
                    first
                        .message
                        .as_ref()
                        .unwrap_or(&"Error de validación".into())
                        .to_string(),
                );
            }
        }
        // Respuesta JSON para fetch, o re-render con errores para form normal
        let accept = headers
            .get("accept")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if accept.contains("application/json") {
            return (
                StatusCode::BAD_REQUEST,
                axum::Json(ContactErrorResponse { ok: false, errors }),
            )
                .into_response();
        }
        // Para form normal: re-render con errores (simplificado: redirige con error genérico)
        warn!(?errors, "Validación fallida en contacto");
        return Redirect::to("/contacto/?error=validation").into_response();
    }

    // 3. Rate limiting (5/hora por IP hash)
    let rate_limiter = &state.contact_rate_limiter;
    if !rate_limiter.try_acquire(&ip_hash_str) {
        warn!(ip_hash = %ip_hash_str, "Rate limit excedido en contacto");
        return (
            StatusCode::TOO_MANY_REQUESTS,
            "Demasiados intentos. Inténtalo de nuevo más tarde.",
        )
            .into_response();
    }

    // 4. Enviar (webhook > SMTP > 500)
    let sender = state
        .contact_sender_override
        .clone()
        .unwrap_or_else(|| build_sender(contact_cfg));
    match sender.send(&form, &ip_hash_str, contact_cfg).await {
        Ok(()) => {
            info!(ip_hash = %ip_hash_str, "Contacto enviado correctamente");
            Redirect::to("/contacto/?sent=1").into_response()
        }
        Err(ContactSendError::NotConfigured) => {
            error!("Contacto: no hay configuración (ni webhook ni SMTP)");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Servicio no disponible temporalmente",
            )
                .into_response()
        }
        Err(ContactSendError::Webhook(e)) => {
            error!(error = %e, "Error enviando contacto por webhook");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Servicio no disponible temporalmente",
            )
                .into_response()
        }
        Err(ContactSendError::Smtp(e)) => {
            error!(error = %e, "Error enviando contacto por SMTP");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Servicio no disponible temporalmente",
            )
                .into_response()
        }
    }
}

/// Extractor opcional de ConnectInfo (para tests y cuando no hay SocketAddr)
pub struct MaybeConnectInfo(pub Option<SocketAddr>);

impl<S> axum::extract::FromRequestParts<S> for MaybeConnectInfo
where
    S: Send + Sync,
{
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(
        parts: &mut axum::http::request::Parts,
        _state: &S,
    ) -> Result<Self, Self::Rejection> {
        let addr = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ci| ci.0);
        Ok(Self(addr))
    }
}

/// Registra rutas de contacto
pub fn register_contact_routes(router: Router<Arc<AppState>>) -> Router<Arc<AppState>> {
    router.route("/contacto/", get(contact_get).post(contact_post))
}
