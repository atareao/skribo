//! Autenticación OIDC (Pocket ID) y sesión firmada.
//!
//! Flujo: Authorization Code + PKCE S256. El estado PKCE se guarda en una
//! cookie firmada temporal (`oidc_pkce`). La sesión autenticada se materializa
//! en la cookie firmada `skribo_session`.

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use cookie::{Cookie, Key, SameSite};
use openidconnect::{
    core::{CoreAuthenticationFlow, CoreClient, CoreProviderMetadata},
    AuthorizationCode, ClaimsVerificationError, ClientId, ClientSecret, CsrfToken,
    EndpointMaybeSet, EndpointNotSet, EndpointSet, IssuerUrl, Nonce, PkceCodeChallenge,
    PkceCodeVerifier, RedirectUrl, Scope, TokenResponse,
};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::RwLock;
use tracing::{info, warn};

use crate::config::settings::AuthSettings;
use crate::error::{AppError, AppResult};
use crate::web::AppState;

/// Email del admin autenticado, inyectado en `request.extensions` por el middleware.
#[derive(Clone, Debug)]
pub struct AdminEmail(pub String);

/// `CoreClient` con endpoints de autorización/token configurados desde discovery.
pub type SkriboCoreClient = CoreClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

pub const SESSION_COOKIE: &str = "skribo_session";
pub const PKCE_COOKIE: &str = "oidc_pkce";
pub const SESSION_MAX_AGE_SECS: i64 = 86_400;
const PKCE_MAX_AGE_SECS: i64 = 600;
const JWKS_CACHE_TTL: Duration = Duration::from_secs(3600);

#[derive(Clone)]
pub struct OidcClient {
    settings: OidcClientConfig,
    cached: Arc<RwLock<Option<CachedClient>>>,
}

#[derive(Clone, Debug)]
struct OidcClientConfig {
    issuer: String,
    client_id: String,
    client_secret: Option<String>,
    redirect_uri: String,
}

#[derive(Clone)]
struct CachedClient {
    client: SkriboCoreClient,
    fetched_at: Instant,
}

impl OidcClient {
    /// Construye el cliente OIDC a partir de la configuración de auth.
    /// No contacta al issuer (lazy); la discovery/JWKS se resuelve al usarlo.
    pub fn from_settings(auth: &AuthSettings) -> AppResult<Self> {
        if auth.oidc_issuer.trim().is_empty() {
            return Err(AppError::Config("oidc_issuer vacío".to_string()));
        }
        if auth.oidc_client_id.trim().is_empty() {
            return Err(AppError::Config("oidc_client_id vacío".to_string()));
        }
        if auth.oidc_redirect_uri.trim().is_empty() {
            return Err(AppError::Config("oidc_redirect_uri vacío".to_string()));
        }
        Ok(Self {
            settings: OidcClientConfig {
                issuer: auth.oidc_issuer.clone(),
                client_id: auth.oidc_client_id.clone(),
                client_secret: auth.oidc_client_secret.clone(),
                redirect_uri: auth.oidc_redirect_uri.clone(),
            },
            cached: Arc::new(RwLock::new(None)),
        })
    }

    fn build_client(&self, metadata: CoreProviderMetadata) -> AppResult<SkriboCoreClient> {
        let client_id = ClientId::new(self.settings.client_id.clone());
        let client_secret = self.settings.client_secret.clone().map(ClientSecret::new);
        let redirect = RedirectUrl::new(self.settings.redirect_uri.clone())
            .map_err(|e| AppError::Config(format!("oidc_redirect_uri inválido: {e}")))?;
        let client = CoreClient::from_provider_metadata(metadata, client_id, client_secret)
            .set_redirect_uri(redirect);
        Ok(client)
    }

    /// Devuelve un `CoreClient` con metadata/JWKS fresca (cache TTL 1h).
    pub async fn get_or_discover(
        &self,
        http: &openidconnect::reqwest::Client,
    ) -> AppResult<SkriboCoreClient> {
        {
            let guard = self.cached.read().await;
            if let Some(cached) = guard.as_ref() {
                if cached.fetched_at.elapsed() < JWKS_CACHE_TTL {
                    return Ok(cached.client.clone());
                }
            }
        }

        let issuer = IssuerUrl::new(self.settings.issuer.clone())
            .map_err(|e| AppError::Config(format!("oidc_issuer inválido: {e}")))?;
        let metadata = CoreProviderMetadata::discover_async(issuer, http)
            .await
            .map_err(|e| AppError::Internal(format!("OIDC discovery falló: {e}")))?;
        let client = self.build_client(metadata)?;

        let mut guard = self.cached.write().await;
        *guard = Some(CachedClient {
            client: client.clone(),
            fetched_at: Instant::now(),
        });
        Ok(client)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct PkceState {
    state: String,
    code_verifier: String,
    nonce: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SessionClaims {
    pub sub: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
    pub error_description: Option<String>,
}

fn now_epoch() -> i64 {
    chrono::Utc::now().timestamp()
}

fn random_b64(nbytes: usize) -> AppResult<String> {
    let mut buf = vec![0u8; nbytes];
    SystemRandom::new()
        .fill(&mut buf)
        .map_err(|_| AppError::Internal("no se pudo generar aleatoriedad".to_string()))?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

/// Política de configuración: un `session_secret` inválido (‹32 bytes) es un
/// error de configuración del servidor, no un fallo de autenticación. Tanto
/// `login()` como `callback()` propagan `AppError::Config` (HTTP 500) vía `?`.
fn signing_key(session_secret: &str) -> AppResult<Key> {
    if session_secret.len() < 32 {
        return Err(AppError::Config(
            "session_secret demasiado corto (mínimo 32 bytes)".to_string(),
        ));
    }
    Ok(Key::from(session_secret.as_bytes()))
}

fn build_cookie(name: &str, value: String, max_age_secs: i64, secure: bool) -> Cookie<'static> {
    Cookie::build((name.to_owned(), value))
        .path("/")
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Lax)
        .max_age(cookie::time::Duration::seconds(max_age_secs))
        .build()
}

fn cookie_secure() -> bool {
    // La spec exige Secure. En tests HTTP locales axum-test lo envía igual.
    true
}

fn encode_signed<T: Serialize>(name: &str, payload: &T, key: &Key) -> AppResult<String> {
    let json = serde_json::to_string(payload)
        .map_err(|e| AppError::Internal(format!("no se pudo serializar cookie {name}: {e}")))?;
    let mut jar = cookie::CookieJar::new();
    jar.signed_mut(key).add(Cookie::new(name.to_owned(), json));
    let encoded = jar
        .get(name)
        .ok_or_else(|| AppError::Internal("no se pudo firmar cookie".to_string()))?
        .value()
        .to_string();
    Ok(encoded)
}

fn decode_signed<T: for<'de> Deserialize<'de>>(
    headers: &HeaderMap,
    name: &str,
    key: &Key,
) -> Option<T> {
    let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
    let mut jar = cookie::CookieJar::new();
    for part in cookie_header.split(';') {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Ok(parsed) = Cookie::parse(trimmed.to_owned()) {
            jar.add_original(parsed);
        }
    }
    let verified = jar.signed(key).get(name)?;
    serde_json::from_str(verified.value()).ok()
}

/// Comparación en tiempo constante para emails (evita timing side-channel).
/// Si las longitudes difieren devuelve false sin comparar contenido byte a byte.
#[allow(deprecated)]
pub(crate) fn emails_match(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    ring::constant_time::verify_slices_are_equal(a, b).is_ok()
}

fn extract_session_claims(headers: &HeaderMap, session_secret: &str) -> Option<SessionClaims> {
    let key = signing_key(session_secret).ok()?;
    let claims: SessionClaims = decode_signed(headers, SESSION_COOKIE, &key)?;
    if claims.exp < now_epoch() {
        return None;
    }
    if claims.sub.trim().is_empty() {
        return None;
    }
    Some(claims)
}

fn redirect(location: &str) -> Response {
    Response::builder()
        .status(StatusCode::FOUND)
        .header(header::LOCATION, location)
        .body(axum::body::Body::empty())
        .unwrap()
}

fn unauthorized_json() -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": "unauthorized" })),
    )
        .into_response()
}

fn unauthorized_json_msg(msg: &str) -> Response {
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({ "error": msg })),
    )
        .into_response()
}

fn forbidden_json(msg: &str) -> Response {
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({ "error": msg })),
    )
        .into_response()
}

fn clear_pkce_cookie(secure: bool) -> Cookie<'static> {
    build_cookie(PKCE_COOKIE, String::new(), 0, secure)
}

fn set_cookie_header(resp: &mut Response, cookie: Cookie<'_>, append: bool) -> AppResult<()> {
    let value = cookie
        .to_string()
        .try_into()
        .map_err(|e| AppError::Internal(format!("Set-Cookie inválido: {e}")))?;
    if append {
        resp.headers_mut().append(header::SET_COOKIE, value);
    } else {
        resp.headers_mut().insert(header::SET_COOKIE, value);
    }
    Ok(())
}

fn response_with_cleared_pkce(mut resp: Response) -> AppResult<Response> {
    let clear = clear_pkce_cookie(cookie_secure());
    set_cookie_header(&mut resp, clear, true)?;
    Ok(resp)
}

fn build_http_client() -> AppResult<openidconnect::reqwest::Client> {
    openidconnect::reqwest::ClientBuilder::new()
        .redirect(openidconnect::reqwest::redirect::Policy::none())
        .build()
        .map_err(|e| AppError::Internal(format!("no se pudo construir cliente HTTP: {e}")))
}

pub async fn oidc_client_for_state(state: &Arc<AppState>) -> AppResult<OidcClient> {
    let cfg = state.settings.get();
    let fingerprint = format!(
        "{}|{}|{}|{}",
        cfg.auth.oidc_issuer,
        cfg.auth.oidc_client_id,
        cfg.auth.oidc_redirect_uri,
        cfg.auth.oidc_client_secret.as_deref().unwrap_or("")
    );
    {
        let guard = state.oidc_client.read().await;
        if let Some((fp, client)) = guard.as_ref() {
            if fp == &fingerprint {
                return Ok(client.clone());
            }
        }
    }
    let client = OidcClient::from_settings(&cfg.auth)?;
    let mut guard = state.oidc_client.write().await;
    *guard = Some((fingerprint, client.clone()));
    Ok(client)
}

pub async fn login(State(state): State<Arc<AppState>>) -> AppResult<Response> {
    let cfg = state.settings.get();
    let client_entry = oidc_client_for_state(&state).await?;
    let http = build_http_client()?;
    let core = client_entry.get_or_discover(&http).await?;
    let state_str = random_b64(32)?;
    let nonce_str = random_b64(32)?;
    let state_token = CsrfToken::new(state_str.clone());
    let nonce = Nonce::new(nonce_str.clone());
    let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
    let (authorize_url, csrf, returned_nonce) = core
        .authorize_url(
            CoreAuthenticationFlow::AuthorizationCode,
            move || state_token.clone(),
            move || nonce.clone(),
        )
        .add_scope(Scope::new("email".to_string()))
        .set_pkce_challenge(challenge)
        .url();
    let _ = (csrf, returned_nonce);
    // Misma validación de configuración que callback: session_secret inválido es error de config.
    let key = signing_key(&cfg.auth.session_secret)?;
    let payload = PkceState {
        state: state_str,
        code_verifier: verifier.secret().to_string(),
        nonce: nonce_str,
    };
    let value = encode_signed(PKCE_COOKIE, &payload, &key)?;
    let cookie = build_cookie(PKCE_COOKIE, value, PKCE_MAX_AGE_SECS, cookie_secure());
    let mut resp = redirect(authorize_url.as_str());
    set_cookie_header(&mut resp, cookie, false)?;
    Ok(resp)
}

pub async fn callback(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<CallbackQuery>,
) -> AppResult<Response> {
    let cfg = state.settings.get();
    // Misma política que login(): session_secret inválido es un error de configuración.
    let key = signing_key(&cfg.auth.session_secret)?;

    if let Some(err) = params.error.as_deref() {
        let desc = params.error_description.as_deref().unwrap_or("");
        warn!(
            error = err,
            description = desc,
            "OIDC callback error del IdP"
        );
        return response_with_cleared_pkce(unauthorized_json());
    }
    let code = params.code.clone().unwrap_or_default();
    if code.is_empty() {
        return response_with_cleared_pkce(unauthorized_json());
    }
    let pkce: PkceState = match decode_signed(&headers, PKCE_COOKIE, &key) {
        Some(v) => v,
        None => return response_with_cleared_pkce(unauthorized_json()),
    };
    let expected_state = params.state.clone().unwrap_or_default();
    if pkce.state != expected_state || expected_state.is_empty() {
        return response_with_cleared_pkce(unauthorized_json());
    }

    let client_entry = oidc_client_for_state(&state).await?;
    let http = build_http_client()?;
    let core = client_entry.get_or_discover(&http).await?;

    let exchange = match core.exchange_code(AuthorizationCode::new(code)) {
        Ok(req) => {
            req.set_pkce_verifier(PkceCodeVerifier::new(pkce.code_verifier.clone()))
                .request_async(&http)
                .await
        }
        Err(e) => {
            warn!(error = %e, "no se pudo preparar el intercambio de código");
            return response_with_cleared_pkce(unauthorized_json());
        }
    };
    let token_resp = match exchange {
        Ok(t) => t,
        Err(e) => {
            warn!(error = %e, "fallo al intercambiar code por tokens");
            return response_with_cleared_pkce(unauthorized_json());
        }
    };

    let id_token = match token_resp.id_token() {
        Some(t) => t,
        None => return response_with_cleared_pkce(unauthorized_json()),
    };

    let verifier = core.id_token_verifier();
    let nonce = Nonce::new(pkce.nonce.clone());
    let claims = match id_token.claims(&verifier, &nonce) {
        Ok(c) => c,
        Err(e) => {
            warn!(error = %e, "id_token inválido");
            let msg = match &e {
                ClaimsVerificationError::Expired(_) => "Token expirado",
                _ => "Token inválido",
            };
            return response_with_cleared_pkce(unauthorized_json_msg(msg));
        }
    };

    let email = claims
        .email()
        .map(|e| e.as_str().to_string())
        .unwrap_or_default();
    if email.is_empty() {
        return response_with_cleared_pkce(unauthorized_json());
    }
    if !emails_match(&email, &cfg.auth.admin_email) {
        return response_with_cleared_pkce(forbidden_json("No autorizado"));
    }
    let verified = claims.email_verified().unwrap_or(false);
    if !verified {
        return response_with_cleared_pkce(forbidden_json("Email no verificado"));
    }

    let value = sign_session_value(&email, &key)?;
    let cookie = build_cookie(SESSION_COOKIE, value, SESSION_MAX_AGE_SECS, cookie_secure());
    let clear_pkce = clear_pkce_cookie(cookie_secure());

    info!("login OIDC exitoso");
    let mut resp = redirect("/admin/dashboard");
    set_cookie_header(&mut resp, cookie, true)?;
    set_cookie_header(&mut resp, clear_pkce, true)?;
    Ok(resp)
}

pub async fn logout() -> Response {
    let clear = build_cookie(SESSION_COOKIE, String::new(), 0, cookie_secure());
    let mut resp = redirect("/");
    match clear.to_string().try_into() {
        Ok(v) => {
            resp.headers_mut().insert(header::SET_COOKIE, v);
            resp
        }
        Err(e) => {
            tracing::error!(error = %e, "no se pudo emitir Set-Cookie de logout");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "no se pudo cerrar sesión" })),
            )
                .into_response()
        }
    }
}

pub async fn me(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    email_ext: Option<axum::Extension<AdminEmail>>,
) -> Response {
    let cfg = state.settings.get();
    let configured = &cfg.auth.admin_email;
    if let Some(axum::Extension(admin)) = email_ext.as_ref() {
        if !configured.is_empty() && emails_match(&admin.0, configured) {
            return Json(serde_json::json!({ "email": admin.0 })).into_response();
        }
    }
    match extract_session_claims(&headers, &cfg.auth.session_secret) {
        Some(claims) if !configured.is_empty() && emails_match(&claims.sub, configured) => {
            Json(serde_json::json!({ "email": claims.sub })).into_response()
        }
        _ => unauthorized_json(),
    }
}

/// Extrae y valida la sesión. Devuelve el email si la cookie es válida.
pub fn session_email(headers: &HeaderMap, session_secret: &str) -> Option<String> {
    extract_session_claims(headers, session_secret).map(|c| c.sub)
}

/// Firma una cookie de sesión para un email (útil en tests/handlers).
fn sign_session_value(email: &str, key: &Key) -> AppResult<String> {
    let now = now_epoch();
    let payload = SessionClaims {
        sub: email.to_string(),
        iat: now,
        exp: now + SESSION_MAX_AGE_SECS,
    };
    encode_signed(SESSION_COOKIE, &payload, key)
}

/// Genera el valor firmado de la cookie de sesión (útil para tests de integración).
#[allow(dead_code)] // usado por tests de integración (crate de tests separado)
pub fn session_cookie_value(email: &str, session_secret: &str) -> AppResult<String> {
    let key = signing_key(session_secret)?;
    sign_session_value(email, &key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn key() -> Key {
        Key::from(&[b'x'; 64])
    }

    #[test]
    fn oidc_client_builds_with_valid_config() {
        let auth = AuthSettings {
            oidc_issuer: "https://id.example.com".to_string(),
            oidc_client_id: "skribo".to_string(),
            oidc_client_secret: Some("secret".to_string()),
            oidc_redirect_uri: "https://cms.example.com/auth/oidc/callback".to_string(),
            admin_email: "admin@example.com".to_string(),
            session_secret: "0123456789abcdef0123456789abcdef".to_string(),
            setup_completed: true,
        };
        let client = OidcClient::from_settings(&auth).expect("client");
        assert_eq!(client.settings.issuer, "https://id.example.com");
        assert_eq!(client.settings.client_id, "skribo");
    }

    #[test]
    fn oidc_client_rejects_empty_config() {
        let auth = AuthSettings::default();
        assert!(OidcClient::from_settings(&auth).is_err());
    }

    #[test]
    fn session_cookie_roundtrip_and_attributes() {
        let k = key();
        let value = sign_session_value("admin@example.com", &k).expect("signed");
        let cookie = build_cookie(SESSION_COOKIE, value.clone(), SESSION_MAX_AGE_SECS, true);
        assert_eq!(cookie.name(), SESSION_COOKIE);
        assert!(cookie.http_only().unwrap_or(false));
        assert!(cookie.secure().unwrap_or(false));
        assert_eq!(cookie.same_site(), Some(SameSite::Lax));
        assert_eq!(cookie.path(), Some("/"));
        assert_eq!(
            cookie.max_age().map(|d| d.whole_seconds()),
            Some(SESSION_MAX_AGE_SECS)
        );

        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("{SESSION_COOKIE}={value}")).unwrap(),
        );
        let claims = extract_session_claims(&headers, &"x".repeat(64)).expect("claims");
        assert_eq!(claims.sub, "admin@example.com");
        assert!(claims.exp - claims.iat == SESSION_MAX_AGE_SECS);
    }

    #[test]
    fn session_cookie_rejects_tampered_value() {
        let k = key();
        let mut value = sign_session_value("admin@example.com", &k).expect("signed");
        value.push_str("tampered");
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("{SESSION_COOKIE}={value}")).unwrap(),
        );
        assert!(extract_session_claims(&headers, &"x".repeat(64)).is_none());
    }
}
