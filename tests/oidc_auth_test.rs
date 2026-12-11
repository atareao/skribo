//! Tests de integración OIDC (Grupo 3): login PKCE, callback, cookie de sesión,
//! middleware auth, logout y /api/admin/me. IdP mockeado con wiremock (HS256).

use axum_test::TestServer;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde_json::{json, Value};
use std::sync::Arc;
use tempfile::TempDir;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CLIENT_ID: &str = "skribo-test";
const CLIENT_SECRET: &str = "test-client-secret";
const SESSION_SECRET: &str = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";
const ADMIN_EMAIL: &str = "admin@example.com";

async fn start_idp() -> MockServer {
    let idp = MockServer::start().await;
    let uri = idp.uri();
    let discovery = json!({
        "issuer": uri,
        "authorization_endpoint": format!("{uri}/authorize"),
        "token_endpoint": format!("{uri}/token"),
        "jwks_uri": format!("{uri}/jwks.json"),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["HS256"],
        "scopes_supported": ["openid", "email"],
        "claims_supported": ["sub", "email", "email_verified"]
    });
    Mock::given(method("GET"))
        .and(path("/.well-known/openid-configuration"))
        .respond_with(ResponseTemplate::new(200).set_body_json(discovery))
        .mount(&idp)
        .await;
    let jwks = json!({
        "keys": [{
            "kty": "oct",
            "kid": "test-key",
            "k": URL_SAFE_NO_PAD.encode(CLIENT_SECRET.as_bytes()),
            "alg": "HS256"
        }]
    });
    Mock::given(method("GET"))
        .and(path("/jwks.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(jwks))
        .mount(&idp)
        .await;
    idp
}

async fn create_server(idp_uri: &str) -> (TestServer, Arc<TempDir>) {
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
            ("auth.oidc_issuer", idp_uri, false, "auth", None),
            ("auth.oidc_client_id", CLIENT_ID, false, "auth", None),
            ("auth.oidc_client_secret", CLIENT_SECRET, true, "auth", None),
            (
                "auth.oidc_redirect_uri",
                "http://localhost:8080/auth/oidc/callback",
                false,
                "auth",
                None,
            ),
            ("auth.admin_email", ADMIN_EMAIL, false, "auth", None),
            ("auth.session_secret", SESSION_SECRET, true, "auth", None),
            ("auth.setup_completed", "true", false, "auth", None),
        ])
        .await
        .unwrap();

    let router = skribo::web::create_router(db, config, settings)
        .await
        .unwrap();
    (TestServer::new(router), dir)
}

fn sign_hs256(claims: &Value, secret: &str) -> String {
    let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"HS256","typ":"JWT","kid":"test-key"}"#);
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_string(claims).unwrap());
    let input = format!("{header}.{payload}");
    let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, secret.as_bytes());
    let sig = ring::hmac::sign(&key, input.as_bytes());
    format!("{input}.{}", URL_SAFE_NO_PAD.encode(sig.as_ref()))
}

fn claims(idp_uri: &str, email: &str, verified: bool, exp_offset: i64, nonce: &str) -> Value {
    let now = chrono::Utc::now().timestamp();
    json!({
        "iss": idp_uri,
        "aud": CLIENT_ID,
        "sub": "user-1",
        "iat": now,
        "exp": now + exp_offset,
        "nonce": nonce,
        "email": email,
        "email_verified": verified
    })
}

async fn mount_token(idp: &MockServer, claims: &Value, secret: &str) {
    let jwt = sign_hs256(claims, secret);
    Mock::given(method("POST"))
        .and(path("/token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "access_token": "access-token",
            "token_type": "Bearer",
            "expires_in": 3600,
            "id_token": jwt
        })))
        .mount(idp)
        .await;
}

/// Ejecuta GET /auth/oidc/login y devuelve (state, cookie oidc_pkce, nonce).
async fn start_login(server: &TestServer) -> (String, String, String) {
    let response = server.get("/auth/oidc/login").await;
    assert_eq!(response.status_code(), 302, "login debe redirigir al IdP");
    let location = response
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let url = url::Url::parse(&location).unwrap();
    let mut state = String::new();
    for (k, v) in url.query_pairs() {
        if k == "state" {
            state = v.into_owned();
        }
    }

    let set_cookie = response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|v| v.starts_with("oidc_pkce="))
        .expect("cookie oidc_pkce");
    let pair = set_cookie.split(';').next().unwrap().to_string();
    let signed_value = pair.strip_prefix("oidc_pkce=").unwrap().to_string();

    // Decodificar la cookie firmada para recuperar el nonce (necesario para montar el id_token)
    let key = cookie::Key::from(&[b'x'; 64]);
    let mut jar = cookie::CookieJar::new();
    let parsed = cookie::Cookie::parse(format!("oidc_pkce={signed_value}")).expect("parse cookie");
    jar.add_original(parsed);
    let verified = jar.signed(&key).get("oidc_pkce").expect("pkce firmada");
    let payload: Value = serde_json::from_str(verified.value()).expect("payload pkce JSON");
    let nonce = payload["nonce"].as_str().unwrap().to_string();
    (state, pair, nonce)
}

/// Afirma que la respuesta limpia la cookie temporal `oidc_pkce` (Max-Age=0).
fn assert_pkce_cleared(response: &axum_test::TestResponse) {
    let cookies = set_cookies(response);
    let cleared = cookies
        .iter()
        .find(|c| c.starts_with("oidc_pkce="))
        .expect("oidc_pkce limpiada en callback fallido");
    assert!(
        cleared.contains("Max-Age=0"),
        "oidc_pkce debe limpiarse con Max-Age=0: {cleared}"
    );
}

/// Cookie de sesión firmada pero expirada (exp en el pasado), construida con
/// el mismo formato que emite el callback.
fn expired_session_cookie() -> String {
    let now = chrono::Utc::now().timestamp();
    let payload = json!({
        "sub": ADMIN_EMAIL,
        "iat": now - 90_000,
        "exp": now - 3_600
    });
    let key = cookie::Key::from(SESSION_SECRET.as_bytes());
    let mut jar = cookie::CookieJar::new();
    jar.signed_mut(&key)
        .add(cookie::Cookie::new("skribo_session", payload.to_string()));
    format!(
        "skribo_session={}",
        jar.get("skribo_session").unwrap().value()
    )
}

fn set_cookies(response: &axum_test::TestResponse) -> Vec<String> {
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok().map(|s| s.to_string()))
        .collect()
}

#[tokio::test]
async fn login_redirects_with_pkce_params_and_pkce_cookie() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;

    let response = server.get("/auth/oidc/login").await;
    assert_eq!(response.status_code(), 302);

    let location = response
        .headers()
        .get("location")
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    assert!(
        location.starts_with(&format!("{}/authorize", idp.uri())),
        "location: {location}"
    );
    let url = url::Url::parse(&location).unwrap();
    let qp: std::collections::HashMap<String, String> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    assert_eq!(qp.get("response_type").map(|s| s.as_str()), Some("code"));
    let scope = qp.get("scope").cloned().unwrap_or_default();
    assert!(
        scope.contains("openid") && scope.contains("email"),
        "scope: {scope}"
    );
    assert_eq!(
        qp.get("code_challenge_method").map(|s| s.as_str()),
        Some("S256")
    );
    assert!(!qp
        .get("code_challenge")
        .unwrap_or(&String::new())
        .is_empty());
    assert!(!qp.get("state").unwrap_or(&String::new()).is_empty());

    let cookies = set_cookies(&response);
    let pkce = cookies
        .iter()
        .find(|c| c.starts_with("oidc_pkce="))
        .expect("oidc_pkce");
    assert!(pkce.contains("HttpOnly"), "{pkce}");
    assert!(pkce.contains("Max-Age=600"), "{pkce}");
    for attr in ["Secure", "SameSite=Lax", "Path=/"] {
        assert!(pkce.contains(attr), "falta {attr} en oidc_pkce: {pkce}");
    }
}

async fn do_callback(server: &TestServer, state: &str, pkce_pair: &str) -> axum_test::TestResponse {
    server
        .get(&format!("/auth/oidc/callback?code=test-code&state={state}"))
        .add_header("cookie", pkce_pair)
        .await
}

#[tokio::test]
async fn callback_success_issues_session_cookie_and_redirects() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;
    let (state, pkce_pair, nonce) = start_login(&server).await;
    mount_token(
        &idp,
        &claims(&idp.uri(), ADMIN_EMAIL, true, 3600, &nonce),
        CLIENT_SECRET,
    )
    .await;

    let response = do_callback(&server, &state, &pkce_pair).await;
    assert_eq!(response.status_code(), 302);
    assert_eq!(
        response
            .headers()
            .get("location")
            .unwrap()
            .to_str()
            .unwrap(),
        "/admin/dashboard"
    );

    let cookies = set_cookies(&response);
    let session = cookies
        .iter()
        .find(|c| c.starts_with("skribo_session="))
        .expect("skribo_session");
    for attr in [
        "HttpOnly",
        "Secure",
        "SameSite=Lax",
        "Path=/",
        "Max-Age=86400",
    ] {
        assert!(session.contains(attr), "falta {attr} en: {session}");
    }

    // La cookie emitida permite /api/admin/me
    let pair = session.split(';').next().unwrap().to_string();
    let me = server
        .get("/api/admin/me")
        .add_header("cookie", &pair)
        .await;
    assert_eq!(me.status_code(), 200);
    let body: Value = me.json();
    assert_eq!(body["email"], ADMIN_EMAIL);
}

#[tokio::test]
async fn callback_wrong_email_returns_403_without_session_cookie() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;
    let (state, pkce_pair, nonce) = start_login(&server).await;
    mount_token(
        &idp,
        &claims(&idp.uri(), "otro@example.com", true, 3600, &nonce),
        CLIENT_SECRET,
    )
    .await;

    let response = do_callback(&server, &state, &pkce_pair).await;
    assert_eq!(response.status_code(), 403);
    assert!(!set_cookies(&response)
        .iter()
        .any(|c| c.starts_with("skribo_session=")));
    assert_pkce_cleared(&response);
}

#[tokio::test]
async fn callback_unverified_email_returns_403() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;
    let (state, pkce_pair, nonce) = start_login(&server).await;
    mount_token(
        &idp,
        &claims(&idp.uri(), ADMIN_EMAIL, false, 3600, &nonce),
        CLIENT_SECRET,
    )
    .await;

    let response = do_callback(&server, &state, &pkce_pair).await;
    assert_eq!(response.status_code(), 403);
    assert_pkce_cleared(&response);
}

#[tokio::test]
async fn callback_expired_token_returns_401() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;
    let (state, pkce_pair, nonce) = start_login(&server).await;
    mount_token(
        &idp,
        &claims(&idp.uri(), ADMIN_EMAIL, true, -3600, &nonce),
        CLIENT_SECRET,
    )
    .await;

    let response = do_callback(&server, &state, &pkce_pair).await;
    assert_eq!(response.status_code(), 401);
    let body: Value = response.json();
    assert_eq!(body["error"], "Token expirado");
    assert_pkce_cleared(&response);
}

#[tokio::test]
async fn callback_invalid_signature_returns_401() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;
    let (state, pkce_pair, nonce) = start_login(&server).await;
    mount_token(
        &idp,
        &claims(&idp.uri(), ADMIN_EMAIL, true, 3600, &nonce),
        "wrong-secret",
    )
    .await;

    let response = do_callback(&server, &state, &pkce_pair).await;
    assert_eq!(response.status_code(), 401);
    let body: Value = response.json();
    assert_eq!(body["error"], "Token inválido");
    assert_pkce_cleared(&response);
}

#[tokio::test]
async fn callback_wrong_state_returns_401() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;
    let (_state, pkce_pair, _nonce) = start_login(&server).await;

    let response = do_callback(&server, "wrong-state", &pkce_pair).await;
    assert_eq!(response.status_code(), 401);
    assert_pkce_cleared(&response);
}

#[tokio::test]
async fn protected_routes_require_auth() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;

    let health = server.get("/health").await;
    assert_eq!(health.status_code(), 200);
    let body: Value = health.json();
    assert_eq!(body["status"], "ok");

    let settings = server.get("/api/admin/settings").await;
    assert_eq!(settings.status_code(), 401);
    let body: Value = settings.json();
    assert_eq!(body["error"], "unauthorized");

    let me = server.get("/api/admin/me").await;
    assert_eq!(me.status_code(), 401);

    let admin = server.get("/admin").await;
    assert_eq!(admin.status_code(), 302);
    assert_eq!(
        admin.headers().get("location").unwrap().to_str().unwrap(),
        "/auth/oidc/login"
    );
}

#[tokio::test]
async fn authenticated_me_and_settings_ok() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;

    let value = skribo::api::auth::session_cookie_value(ADMIN_EMAIL, SESSION_SECRET).unwrap();
    let cookie = format!("skribo_session={value}");

    let me = server
        .get("/api/admin/me")
        .add_header("cookie", &cookie)
        .await;
    assert_eq!(me.status_code(), 200);
    let body: Value = me.json();
    assert_eq!(body["email"], ADMIN_EMAIL);

    let settings = server
        .get("/api/admin/settings")
        .add_header("cookie", &cookie)
        .await;
    assert_eq!(settings.status_code(), 200);
}

#[tokio::test]
async fn logout_clears_session_cookie_and_redirects_root() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;

    let response = server.get("/auth/oidc/logout").await;
    assert_eq!(response.status_code(), 302);
    assert_eq!(
        response
            .headers()
            .get("location")
            .unwrap()
            .to_str()
            .unwrap(),
        "/"
    );

    let cookies = set_cookies(&response);
    let cleared = cookies
        .iter()
        .find(|c| c.starts_with("skribo_session="))
        .expect("skribo_session borrada");
    assert!(
        cleared.contains("Max-Age=0") || cleared.contains("Expires=Thu, 01 Jan 1970"),
        "{cleared}"
    );
}

#[tokio::test]
async fn tampered_session_cookie_rejected_by_middleware() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;

    let mut value = skribo::api::auth::session_cookie_value(ADMIN_EMAIL, SESSION_SECRET).unwrap();
    value.push_str("tampered");
    let cookie = format!("skribo_session={value}");

    let me = server
        .get("/api/admin/me")
        .add_header("cookie", &cookie)
        .await;
    assert_eq!(me.status_code(), 401);
    let body: Value = me.json();
    assert_eq!(body["error"], "unauthorized");

    let admin = server.get("/admin").add_header("cookie", &cookie).await;
    assert_eq!(admin.status_code(), 302);
    assert_eq!(
        admin.headers().get("location").unwrap().to_str().unwrap(),
        "/auth/oidc/login"
    );
}

#[tokio::test]
async fn expired_session_cookie_rejected_by_middleware() {
    let idp = start_idp().await;
    let (server, _dir) = create_server(&idp.uri()).await;

    let cookie = expired_session_cookie();

    let me = server
        .get("/api/admin/me")
        .add_header("cookie", &cookie)
        .await;
    assert_eq!(me.status_code(), 401);
    let body: Value = me.json();
    assert_eq!(body["error"], "unauthorized");

    let admin = server.get("/admin").add_header("cookie", &cookie).await;
    assert_eq!(admin.status_code(), 302);
    assert_eq!(
        admin.headers().get("location").unwrap().to_str().unwrap(),
        "/auth/oidc/login"
    );
}
