//! Página de contacto: formulario público (paridad con atareao.es `/contactar/`),
//! validación, captcha aritmética firmada, rate-limiting y envío.
//!
//! - GET /contactar/ → renderiza el formulario real (Nombre o Email + Contenido +
//!   honeypot `atareao_website` + captcha aritmética firmada con HMAC)
//! - POST /contactar/ → honeypot → captcha → valida → rate-limita (5/hr por IP
//!   hash) → envía una notificación vía Valet (`POST /api/notifications`)
//! - GET/POST /contacto/ → 301 permanente a /contactar/ (ruta legacy preservada)
//! - Honeypot lleno → éxito silencioso (303), sin rate-limit, sin envío
//! - ?sent=1 → feedback de éxito; ?error=captcha|validation → feedback de error
//!
//! El envío reutiliza la integración Valet ya existente en settings
//! (`valet.endpoint` + `valet.api_key`); no hay settings propios de contacto ni SMTP.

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
use ring::hmac::{self, Key as HmacKey, HMAC_SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tracing::{error, info, warn};
use validator::Validate;

use crate::config::settings::ValetSettings;
use crate::public::templates::render_template;
use crate::web::AppState;
use serde_json::json;

/// Formulario de contacto recibido del usuario (paridad con el form real de
/// atareao.es: campo combinado "Nombre o Email" + "Contenido" + honeypot
/// `atareao_website` + captcha aritmética firmada).
#[derive(Debug, Deserialize, Validate)]
pub struct ContactForm {
    #[validate(length(
        min = 1,
        max = 254,
        message = "Indica tu nombre o email (máx. 254 caracteres)"
    ))]
    pub contact_name_email: String,

    #[validate(length(
        min = 10,
        max = 5000,
        message = "El contenido debe tener entre 10 y 5000 caracteres"
    ))]
    pub contact_content: String,

    /// Honeypot (campo oculto `atareao_website`): debe venir vacío. Si tiene
    /// contenido → spam silencioso (303 éxito), sin rate-limit ni envío.
    #[validate(length(max = 200, message = "Honeypot demasiado largo"))]
    pub atareao_website: String,

    /// Captcha aritmética (paridad real): operandos + firma HMAC + respuesta.
    /// Se verifican a mano en `captcha_verify` (no vía `validator`).
    pub atareao_captcha_a: String,
    pub atareao_captcha_b: String,
    pub atareao_captcha_sig: String,
    pub atareao_captcha_answer: String,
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
    /// Envía el formulario de contacto. Devuelve Ok(()) si se envió, Err si
    /// Valet no está configurado o el envío falla.
    async fn send(
        &self,
        form: &ContactForm,
        ip_hash: &str,
        config: &ValetSettings,
    ) -> Result<(), ContactSendError>;
}

/// Errores al enviar contacto
#[derive(Debug, thiserror::Error)]
pub enum ContactSendError {
    #[error("Valet no configurado (activa Valet en ajustes y define endpoint y API key)")]
    NotConfigured,
    #[error("Error enviando a Valet: {0}")]
    Valet(String),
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

/// Operandos de la captcha aritmética (paridad con atareao.es): 1..=10.
const CAPTCHA_MIN: i64 = 1;
const CAPTCHA_MAX: i64 = 10;

/// Firma HMAC-SHA256 (hex) de los operandos `"{a}|{b}"` usando el secreto de
/// sesión del sitio (`auth.session_secret`) como clave. Stateless: la firma
/// depende solo de (a, b, secreto), así que el mismo par es verificable varias
/// veces sin estado en servidor (el rate-limit acota el reuso).
fn captcha_sign(secret: &str, a: i64, b: i64) -> String {
    let key = HmacKey::new(HMAC_SHA256, secret.as_bytes());
    let tag = hmac::sign(&key, format!("{a}|{b}").as_bytes());
    hex::encode(tag.as_ref())
}

/// Genera un reto fresco: operandos aleatorios (1..=10) + firma HMAC.
fn captcha_challenge(secret: &str) -> (i64, i64, String) {
    let rng = SystemRandom::new();
    let mut buf = [0u8; 2];
    rng.fill(&mut buf).expect("SystemRandom del SO disponible");
    let span = CAPTCHA_MAX - CAPTCHA_MIN + 1;
    let a = CAPTCHA_MIN + i64::from(buf[0]) % span;
    let b = CAPTCHA_MIN + i64::from(buf[1]) % span;
    let sig = captcha_sign(secret, a, b);
    (a, b, sig)
}

/// Verifica la captcha: la firma debe ser válida (comparación en tiempo
/// constante) y la respuesta debe ser `a + b`.
fn captcha_verify(secret: &str, form: &ContactForm) -> bool {
    let parsed = (
        form.atareao_captcha_a.parse::<i64>(),
        form.atareao_captcha_b.parse::<i64>(),
        form.atareao_captcha_answer.parse::<i64>(),
    );
    let (Ok(a), Ok(b), Ok(answer)) = parsed else {
        return false;
    };
    let expected = captcha_sign(secret, a, b);
    let sig_ok = ct_eq(expected.as_bytes(), form.atareao_captcha_sig.as_bytes());
    sig_ok && a + b == answer
}

/// Comparación en tiempo constante (verifica la firma de la captcha sin fugas
/// por timing). Longitudes distintas → false.
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Implementación: envío vía Valet (`POST /api/notifications` con Bearer ingest
/// token). Reutiliza la integración Valet existente (`valet.endpoint` +
/// `valet.api_key`); no hay settings propios de contacto.
pub struct ValetSender {
    client: reqwest::Client,
}

impl ValetSender {
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::new(),
        }
    }

    /// Límite de Valet para `message` en bytes (tras trim); ver
    /// valet/docs/api-notifications.md. Más largo → Valet responde 400.
    const MESSAGE_MAX_BYTES: usize = 4096;

    /// URL de notificaciones desde el endpoint base de Valet. Si el endpoint ya
    /// trae la ruta `/api/notifications`, no la duplica.
    fn notifications_url(endpoint: &str) -> String {
        let base = endpoint.trim_end_matches('/');
        if base.ends_with("/api/notifications") {
            base.to_string()
        } else {
            format!("{base}/api/notifications")
        }
    }

    /// Recorta a máx. `max_bytes` bytes sin partir caracteres UTF-8. Valet
    /// cuenta bytes y el formulario cuenta caracteres; esto garantiza que Valet
    /// acepte el mensaje aunque el contenido sea multibyte.
    fn truncate_bytes(s: &str, max_bytes: usize) -> &str {
        if s.len() <= max_bytes {
            return s;
        }
        let mut end = max_bytes;
        while end > 0 && !s.is_char_boundary(end) {
            end -= 1;
        }
        &s[..end]
    }
}

impl Default for ValetSender {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait::async_trait]
impl ContactSender for ValetSender {
    async fn send(
        &self,
        form: &ContactForm,
        ip_hash: &str,
        config: &ValetSettings,
    ) -> Result<(), ContactSendError> {
        if !config.enabled || config.endpoint.trim().is_empty() || config.api_key.trim().is_empty()
        {
            return Err(ContactSendError::NotConfigured);
        }

        let url = Self::notifications_url(config.endpoint.trim());
        let payload = json!({
            "title": format!("Contacto: {}", form.contact_name_email),
            "message": Self::truncate_bytes(form.contact_content.trim(), Self::MESSAGE_MAX_BYTES),
            "origin": "skribo",
            "author": "skribo",
            "level": "info",
            "metadata": {
                "name_email": form.contact_name_email,
                "ip_hash": ip_hash,
            },
        });

        let resp = self
            .client
            .post(&url)
            .bearer_auth(config.api_key.trim())
            .json(&payload)
            .send()
            .await
            .map_err(|e| ContactSendError::Valet(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(ContactSendError::Valet(format!(
                "Valet respondió HTTP {}",
                resp.status()
            )));
        }

        Ok(())
    }
}

/// GET /contactar/ — Renderiza el formulario de contacto (paridad con el real).
pub async fn contact_get(
    State(state): State<Arc<AppState>>,
    Query(query): Query<ContactQuery>,
) -> Response {
    let config = state.settings.get();
    let show_success = query.sent.as_deref() == Some("1");
    let error_kind = query.error.clone().unwrap_or_default();
    let show_error = !error_kind.is_empty();

    // Captcha aritmética fresca: operandos aleatorios + firma HMAC.
    let (captcha_a, captcha_b, captcha_sig) = captcha_challenge(&config.auth.session_secret);

    let ctx = json!({
        "full_title": "Contactar",
        "meta_description": "Envíanos un mensaje",
        "canonical": format!("{}/contactar/", config.general.site_url.trim_end_matches('/')),
        "og_title": "Contactar",
        "og_description": "Envíanos un mensaje",
        "og_type": "website",
        "og_image": "",
        "show_success": show_success,
        "show_error": show_error,
        "error_kind": error_kind,
        "captcha_a": captcha_a,
        "captcha_b": captcha_b,
        "captcha_sig": captcha_sig,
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

/// POST /contactar/ — Procesa el formulario de contacto.
pub async fn contact_post(
    State(state): State<Arc<AppState>>,
    MaybeConnectInfo(connect_addr): MaybeConnectInfo,
    headers: HeaderMap,
    Form(form): Form<ContactForm>,
) -> Response {
    let config = state.settings.get();

    let trust_proxy = state.config.trust_proxy;
    let ip = client_ip(&headers, connect_addr, trust_proxy);
    let ip_hash_str = ip_hash(&ip);

    // 1. Honeypot: si atareao_website tiene contenido → éxito silencioso, sin
    //    rate-limit ni envío (el bot "pasa" sin descubrir el truco).
    if !form.atareao_website.trim().is_empty() {
        info!(ip_hash = %ip_hash_str, "Honeypot detectado, éxito silencioso");
        return Redirect::to("/contactar/?sent=1").into_response();
    }

    // 2. Captcha aritmética firmada: firma HMAC inválida o respuesta errónea.
    if !captcha_verify(&config.auth.session_secret, &form) {
        warn!(ip_hash = %ip_hash_str, "Captcha inválida en contacto");
        return Redirect::to("/contactar/?error=captcha").into_response();
    }

    // 3. Validación con validator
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
        // Respuesta JSON para fetch, o redirect con error genérico para el form.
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
        warn!(?errors, "Validación fallida en contacto");
        return Redirect::to("/contactar/?error=validation").into_response();
    }

    // 4. Rate limiting (5/hora por IP hash)
    let rate_limiter = &state.contact_rate_limiter;
    if !rate_limiter.try_acquire(&ip_hash_str) {
        warn!(ip_hash = %ip_hash_str, "Rate limit excedido en contacto");
        return (
            StatusCode::TOO_MANY_REQUESTS,
            "Demasiados intentos. Inténtalo de nuevo más tarde.",
        )
            .into_response();
    }

    // 5. Enviar vía Valet (500 si Valet no está configurado o el envío falla)
    let sender = state
        .contact_sender_override
        .clone()
        .unwrap_or_else(|| Arc::new(ValetSender::new()));
    match sender.send(&form, &ip_hash_str, &config.valet).await {
        Ok(()) => {
            info!(ip_hash = %ip_hash_str, "Contacto enviado a Valet");
            Redirect::to("/contactar/?sent=1").into_response()
        }
        Err(e) => {
            error!(error = %e, "Error enviando contacto vía Valet");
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

/// GET/POST /contacto/ — 301 permanente a /contactar/ (ruta legacy preservada;
/// el form nativo vive ahora en `/contactar/`, paridad con atareao.es).
/// 301 a mano (no `Redirect::permanent`, que en axum 0.8 emite 308): el SEO
/// quiere 301 "Moved Permanently" para transferir el link-equity.
async fn contacto_legacy() -> Response {
    Response::builder()
        .status(StatusCode::MOVED_PERMANENTLY)
        .header(axum::http::header::LOCATION, "/contactar/")
        .body(axum::body::Body::empty())
        .unwrap_or_else(|_| StatusCode::MOVED_PERMANENTLY.into_response())
}

/// Registra rutas de contacto
pub fn register_contact_routes(router: Router<Arc<AppState>>) -> Router<Arc<AppState>> {
    router
        .route("/contactar/", get(contact_get).post(contact_post))
        .route("/contacto/", get(contacto_legacy).post(contacto_legacy))
}
