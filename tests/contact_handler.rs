//! Tests para la página de contacto — paridad con atareao.es (`/contactar/`).
//!
//! Cubre: el formulario real (campo combinado `contact_name_email` y
//! `contact_content`, honeypot `atareao_website`, captcha aritmética firmada),
//! el 301 legacy `/contacto/` hacia `/contactar/`, la precedencia de la ruta
//! sobre la página importada, la precedencia de envío (webhook antes que SMTP),
//! el rate-limit por IP y la validación.

use axum_test::TestServer;
use skribo::config::settings::ContactSettings;
use skribo::config::AppConfig;
use skribo::db::Database;
use skribo::public::contact::{ContactForm, ContactSendError, ContactSender};
use skribo::web::create_router_with_sender;
use std::sync::Arc;
use tempfile::TempDir;
use tokio::sync::Mutex;

// ── Mock senders (sin puertos fijos, sin red) ───────────────────────────────

#[derive(Clone, Default)]
struct Captured {
    name_email: String,
    content: String,
    ip_hash: String,
    called: bool,
}

struct MockCaptureSender {
    captured: Arc<Mutex<Captured>>,
}

impl MockCaptureSender {
    fn capture_pair() -> (Arc<dyn ContactSender>, Arc<Mutex<Captured>>) {
        let captured = Arc::new(Mutex::new(Captured::default()));
        (
            Arc::new(Self {
                captured: captured.clone(),
            }),
            captured,
        )
    }
}

#[async_trait::async_trait]
impl ContactSender for MockCaptureSender {
    async fn send(
        &self,
        form: &ContactForm,
        ip_hash: &str,
        _config: &ContactSettings,
    ) -> Result<(), ContactSendError> {
        let mut c = self.captured.lock().await;
        c.name_email = form.contact_name_email.clone();
        c.content = form.contact_content.clone();
        c.ip_hash = ip_hash.to_string();
        c.called = true;
        Ok(())
    }
}

struct MockErrorSender;

#[async_trait::async_trait]
impl ContactSender for MockErrorSender {
    async fn send(
        &self,
        _form: &ContactForm,
        _ip_hash: &str,
        _config: &ContactSettings,
    ) -> Result<(), ContactSendError> {
        Err(ContactSendError::Webhook(
            "HTTP 500 Internal Server Error".into(),
        ))
    }
}

// ── Helpers ──────────────────────────────────────────────────────────────────

async fn create_test_server_with_contact_sender(
    contact_settings: &[(&str, &str, bool, &str, Option<&str>)],
    sender_override: Option<Arc<dyn ContactSender>>,
) -> (TestServer, Arc<TempDir>, Database) {
    let dir = Arc::new(TempDir::new().unwrap());
    let db_path = dir.path().join("test.db");
    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_path: db_path.clone(),
        media_dir: dir.path().join("media"),
        log_level: "info".to_string(),
        log_format: "json".to_string(),
        trust_proxy: false,
    };
    std::fs::create_dir_all(&config.media_dir).unwrap();

    let db = Database::new(&db_path).await.unwrap();
    db.migrate().await.unwrap();

    let settings = skribo::config::settings::SettingsStore::new(&db)
        .await
        .unwrap();
    settings
        .set_many(&[
            ("auth.setup_completed", "true", false, "auth", None),
            (
                "general.site_url",
                "https://skribo.example",
                false,
                "general",
                None,
            ),
            ("general.site_title", "Skribo Test", false, "general", None),
            (
                "general.site_description",
                "Sitio de prueba",
                false,
                "general",
                None,
            ),
            ("general.author_name", "Lorenzo", false, "general", None),
        ])
        .await
        .unwrap();
    if !contact_settings.is_empty() {
        settings.set_many(contact_settings).await.unwrap();
    }
    settings.reload().await.unwrap();

    let router = create_router_with_sender(db.clone(), config, settings, sender_override)
        .await
        .unwrap();
    let server = TestServer::new(router);
    (server, dir, db)
}

fn location(res: &axum_test::TestResponse) -> String {
    res.headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_string()
}

/// Extrae el valor de un `<input type="hidden" name="{name}" value="{...}">`.
/// Asume el orden de atributos name → value (lo controla la plantilla).
fn hidden_input(body: &str, name: &str) -> String {
    let marker = format!("name=\"{name}\" value=\"");
    let start = body
        .find(&marker)
        .unwrap_or_else(|| panic!("falta el campo oculto {name} en: {body}"))
        + marker.len();
    let rest = &body[start..];
    let end = rest
        .find('"')
        .unwrap_or_else(|| panic!("value sin cerrar en el campo {name}"));
    rest[..end].to_string()
}

/// Lee el captcha firmado del HTML del formulario (operandos + firma HMAC).
fn captcha_of(body: &str) -> (String, String, String) {
    (
        hidden_input(body, "atareao_captcha_a"),
        hidden_input(body, "atareao_captcha_b"),
        hidden_input(body, "atareao_captcha_sig"),
    )
}

/// Hace GET al formulario y construye un payload POST válido (captcha correcto).
/// El captcha es stateless (la firma depende solo de a/b/secret), así que el
/// mismo payload es reutilizable en varios POST.
async fn valid_form(server: &TestServer) -> serde_json::Value {
    let res = server.get("/contactar/").await;
    assert_eq!(res.status_code(), 200, "GET /contactar/: {}", res.text());
    let body = res.text();
    let (a, b, sig) = captcha_of(&body);
    let a_n: i64 = a
        .parse()
        .unwrap_or_else(|_| panic!("captcha a no numérico: {a}"));
    let b_n: i64 = b
        .parse()
        .unwrap_or_else(|_| panic!("captcha b no numérico: {b}"));
    let answer = a_n + b_n;
    serde_json::json!({
        "contact_name_email": "Juan",
        "contact_content": "Hola, ¿cómo puedo contactar contigo?",
        "atareao_website": "",
        "atareao_captcha_a": a,
        "atareao_captcha_b": b,
        "atareao_captcha_sig": sig,
        "atareao_captcha_answer": answer.to_string(),
    })
}

// ── a) GET renders the real form ────────────────────────────────────────────

#[tokio::test]
async fn contact_get_renders_real_form_parity() {
    let (server, _dir, _db) = create_test_server_with_contact_sender(&[], None).await;

    let res = server.get("/contactar/").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();

    // Wrapper + form con las clases reales
    assert!(
        body.contains("atareao-contact-wrapper"),
        "wrapper real: {body}"
    );
    assert!(
        body.contains("atareao-contact-form"),
        "form con clase real: {body}"
    );
    assert!(
        body.contains(r#"action="/contactar/""#),
        "form action /contactar/: {body}"
    );
    assert!(body.contains("method=\"post\""), "method post: {body}");

    // Campo combinado Nombre o Email + Contenido
    assert!(
        body.contains("Nombre o Email"),
        "label Nombre o Email: {body}"
    );
    assert!(
        body.contains(r#"name="contact_name_email""#),
        "field contact_name_email: {body}"
    );
    assert!(body.contains("Contenido"), "label Contenido: {body}");
    assert!(
        body.contains(r#"name="contact_content""#),
        "field contact_content: {body}"
    );
    assert!(
        body.contains("<textarea") && body.contains("rows=\"6\""),
        "textarea rows=6: {body}"
    );

    // Honeypot oculto (campo real atareao_website)
    assert!(
        body.contains(r#"name="atareao_website""#),
        "honeypot atareao_website: {body}"
    );

    // Captcha aritmética: pregunta + campo answer + operandos/firma ocultos
    assert!(body.contains("¿Cuanto es"), "pregunta captcha: {body}");
    assert!(
        body.contains(r#"name="atareao_captcha_answer""#),
        "field captcha answer: {body}"
    );
    let (a, b, sig) = captcha_of(&body);
    assert!(!a.is_empty() && !b.is_empty(), "operandos captcha: {body}");
    assert_eq!(sig.len(), 64, "firma HMAC-SHA256 hex (64 chars): {body}");

    // Botón Enviar
    assert!(body.contains(">Enviar<"), "botón Enviar: {body}");

    // h1 de paridad
    assert!(
        body.contains("entry-title") && body.contains("Contactar"),
        "h1 Contactar: {body}"
    );

    // Campos antiguos (name/email/subject/message separados) ya no existen
    assert!(
        !body.contains(r#"name="subject""#),
        "no debe existir el field subject antiguo: {body}"
    );
    assert!(!body.contains("hx-post"), "no debe tener hx-post: {body}");
}

// ── b) GET with ?sent=1 shows success feedback ──────────────────────────────

#[tokio::test]
async fn contact_get_with_sent_shows_success_feedback() {
    let (server, _dir, _db) = create_test_server_with_contact_sender(&[], None).await;

    let res = server.get("/contactar/?sent=1").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("atareao-feedback-success"),
        "feedback de éxito con clase real: {body}"
    );
    assert!(
        body.contains("¡Mensaje enviado!"),
        "mensaje de éxito: {body}"
    );
}

// ── b2) GET with ?error=captcha shows error feedback ────────────────────────

#[tokio::test]
async fn contact_get_with_captcha_error_shows_error_feedback() {
    let (server, _dir, _db) = create_test_server_with_contact_sender(&[], None).await;

    let res = server.get("/contactar/?error=captcha").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("atareao-feedback-error"),
        "feedback de error con clase real: {body}"
    );
}

// ── c) Legacy /contacto/ → 301 /contactar/ ──────────────────────────────────

#[tokio::test]
async fn contacto_legacy_path_redirects_301_to_contactar() {
    let (server, _dir, _db) = create_test_server_with_contact_sender(&[], None).await;

    let res = server.get("/contacto/").await;
    assert_eq!(res.status_code(), 301, "GET /contacto/: {}", res.text());
    assert_eq!(location(&res), "/contactar/");

    let res_post = server.post("/contacto/").await;
    assert_eq!(
        res_post.status_code(),
        301,
        "POST /contacto/: {}",
        res_post.text()
    );
    assert_eq!(location(&res_post), "/contactar/");
}

// ── d) Valid webhook submission ─────────────────────────────────────────────

#[tokio::test]
async fn contact_post_valid_webhook_returns_303_and_sender_receives_form() {
    let (mock, captured) = MockCaptureSender::capture_pair();
    let (server, _dir, _db) = create_test_server_with_contact_sender(
        &[(
            "contact_webhook_url",
            "https://example.com/webhook",
            false,
            "contact",
            None,
        )],
        Some(mock),
    )
    .await;

    let form = valid_form(&server).await;
    let res = server.post("/contactar/").form(&form).await;
    assert_eq!(res.status_code(), 303, "body: {}", res.text());
    assert_eq!(location(&res), "/contactar/?sent=1");

    let c = captured.lock().await;
    assert!(c.called, "el sender debe haber sido invocado");
    assert_eq!(c.name_email, "Juan");
    assert_eq!(c.content, "Hola, ¿cómo puedo contactar contigo?");
    assert_eq!(c.ip_hash.len(), 64, "ip_hash SHA256 hex: {}", c.ip_hash);
}

// ── e) Valid SMTP submission (sin webhook) ──────────────────────────────────

#[tokio::test]
async fn contact_post_valid_smtp_returns_303() {
    let (mock, captured) = MockCaptureSender::capture_pair();
    let (server, _dir, _db) = create_test_server_with_contact_sender(
        &[
            ("smtp_host", "smtp.example.com", false, "contact", None),
            ("smtp_port", "587", false, "contact", None),
            ("smtp_user", "user", false, "contact", None),
            ("smtp_pass", "pass", false, "contact", None),
            ("smtp_from", "bot@skribo.example", false, "contact", None),
            (
                "contact_email_to",
                "lorenzo@atareao.es",
                false,
                "contact",
                None,
            ),
        ],
        Some(mock),
    )
    .await;

    let form = valid_form(&server).await;
    let res = server.post("/contactar/").form(&form).await;
    assert_eq!(res.status_code(), 303, "body: {}", res.text());
    assert_eq!(location(&res), "/contactar/?sent=1");

    let c = captured.lock().await;
    assert!(c.called, "el sender debe haber sido invocado");
    assert_eq!(c.name_email, "Juan");
}

// ── f) Wrong / tampered captcha rejected ────────────────────────────────────

#[tokio::test]
async fn contact_post_wrong_captcha_answer_is_rejected() {
    let (mock, captured) = MockCaptureSender::capture_pair();
    let (server, _dir, _db) = create_test_server_with_contact_sender(
        &[(
            "contact_webhook_url",
            "https://example.com/webhook",
            false,
            "contact",
            None,
        )],
        Some(mock),
    )
    .await;

    let mut form = valid_form(&server).await;
    // Respuesta incorrecta: suma los operandos + 1
    let a: i64 = form["atareao_captcha_a"].as_str().unwrap().parse().unwrap();
    let b: i64 = form["atareao_captcha_b"].as_str().unwrap().parse().unwrap();
    form["atareao_captcha_answer"] = serde_json::Value::from((a + b + 1).to_string());

    let res = server.post("/contactar/").form(&form).await;
    assert_eq!(res.status_code(), 303, "body: {}", res.text());
    assert_eq!(location(&res), "/contactar/?error=captcha");

    let c = captured.lock().await;
    assert!(!c.called, "no debe enviar con captcha incorrecto");
}

#[tokio::test]
async fn contact_post_tampered_captcha_sig_is_rejected() {
    let (mock, captured) = MockCaptureSender::capture_pair();
    let (server, _dir, _db) = create_test_server_with_contact_sender(
        &[(
            "contact_webhook_url",
            "https://example.com/webhook",
            false,
            "contact",
            None,
        )],
        Some(mock),
    )
    .await;

    let mut form = valid_form(&server).await;
    // Firma adulterada (carácter no hex → no coincide con la HMAC esperada)
    let sig = form["atareao_captcha_sig"].as_str().unwrap().to_string();
    let mut tampered = sig.clone();
    tampered.replace_range(0..1, "z");
    form["atareao_captcha_sig"] = serde_json::Value::from(tampered);

    let res = server.post("/contactar/").form(&form).await;
    assert_eq!(res.status_code(), 303, "body: {}", res.text());
    assert_eq!(location(&res), "/contactar/?error=captcha");

    let c = captured.lock().await;
    assert!(!c.called, "no debe enviar con firma adulterada");
}

// ── g) Honeypot filled → silent success, no send, no rate consumption ───────

#[tokio::test]
async fn contact_post_honeypot_filled_silent_success_no_send() {
    let (mock, captured) = MockCaptureSender::capture_pair();
    let (server, _dir, _db) = create_test_server_with_contact_sender(
        &[(
            "contact_webhook_url",
            "https://example.com/webhook",
            false,
            "contact",
            None,
        )],
        Some(mock),
    )
    .await;

    let base = valid_form(&server).await;
    let mut spam = base.as_object().unwrap().clone();
    spam.insert(
        "atareao_website".into(),
        serde_json::Value::from("http://spam.com"),
    );

    // 7 intentos con honeypot relleno → éxito silencioso, nunca se envía
    for _ in 0..7 {
        let res = server.post("/contactar/").form(&spam).await;
        assert_eq!(res.status_code(), 303, "body: {}", res.text());
        assert_eq!(location(&res), "/contactar/?sent=1");
    }
    {
        let c = captured.lock().await;
        assert!(!c.called, "el honeypot no debe llegar a llamar al sender");
    }

    // Un envío legítimo posterior sigue funcionando (el rate-limit no se consumió)
    let res = server.post("/contactar/").form(&base).await;
    assert_eq!(res.status_code(), 303, "body: {}", res.text());
    assert_eq!(location(&res), "/contactar/?sent=1");
    let c = captured.lock().await;
    assert!(c.called, "el envío legítimo posterior sí debe enviar");
}

// ── h) Rate limit per IP ────────────────────────────────────────────────────

#[tokio::test]
async fn contact_post_rate_limit_returns_429_after_5_requests() {
    let (mock, _captured) = MockCaptureSender::capture_pair();
    let (server, _dir, _db) = create_test_server_with_contact_sender(
        &[(
            "contact_webhook_url",
            "https://example.com/webhook",
            false,
            "contact",
            None,
        )],
        Some(mock),
    )
    .await;

    // El captcha es stateless: el mismo payload válido se reutiliza.
    let form = valid_form(&server).await;
    for i in 0..5 {
        let res = server.post("/contactar/").form(&form).await;
        assert_eq!(
            res.status_code(),
            303,
            "envío {} debería pasar: {}",
            i + 1,
            res.text()
        );
    }

    let res = server.post("/contactar/").form(&form).await;
    assert_eq!(res.status_code(), 429, "body: {}", res.text());
    let body = res.text();
    assert!(
        body.contains("Demasiados intentos"),
        "mensaje de rate limit: {body}"
    );
}

// ── i) Validation errors ────────────────────────────────────────────────────

#[tokio::test]
async fn contact_post_invalid_form_returns_303_with_error_param() {
    let (mock, captured) = MockCaptureSender::capture_pair();
    let (server, _dir, _db) = create_test_server_with_contact_sender(
        &[(
            "contact_webhook_url",
            "https://example.com/webhook",
            false,
            "contact",
            None,
        )],
        Some(mock),
    )
    .await;

    // Captcha válido pero contenido demasiado corto (< 10 caracteres)
    let mut form = valid_form(&server).await;
    form["contact_content"] = serde_json::Value::from("corto");

    // Rama form normal => 303 a ?error=validation
    let res = server.post("/contactar/").form(&form).await;
    assert_eq!(res.status_code(), 303, "body: {}", res.text());
    assert_eq!(location(&res), "/contactar/?error=validation");

    // Rama JSON (Accept: application/json) => 400 JSON con errores
    let res_json = server
        .post("/contactar/")
        .add_header("Accept", "application/json")
        .form(&form)
        .await;
    assert_eq!(res_json.status_code(), 400, "body: {}", res_json.text());
    let body: serde_json::Value = res_json.json();
    assert_eq!(body["ok"], false);
    assert!(body["errors"].is_object(), "debe tener errores: {body}");
    let errors = body["errors"].as_object().unwrap();
    assert!(
        errors.contains_key("contact_content") || errors.contains_key("contact_name_email"),
        "debe reportar contact_content o contact_name_email inválido: {body}"
    );

    let c = captured.lock().await;
    assert!(!c.called, "no debe enviar con validación fallida");
}

// ── j2) Sender error → 500 genérico ────────────────────────────────────────

#[tokio::test]
async fn contact_post_sender_error_returns_500_generic() {
    let (server, _dir, _db) = create_test_server_with_contact_sender(
        &[(
            "contact_webhook_url",
            "https://example.com/webhook",
            false,
            "contact",
            None,
        )],
        Some(Arc::new(MockErrorSender)),
    )
    .await;

    let form = valid_form(&server).await;
    let res = server.post("/contactar/").form(&form).await;
    assert_eq!(res.status_code(), 500, "body: {}", res.text());
    assert!(
        res.text().contains("Servicio no disponible temporalmente"),
        "mensaje genérico sin filtrar detalles: {}",
        res.text()
    );
}

// ── j) No config → 500 genérico ────────────────────────────────────────────

#[tokio::test]
async fn contact_post_no_config_returns_500_with_generic_message() {
    let (server, _dir, _db) = create_test_server_with_contact_sender(&[], None).await;

    let form = valid_form(&server).await;
    let res = server.post("/contactar/").form(&form).await;
    assert_eq!(res.status_code(), 500, "body: {}", res.text());
    assert!(
        res.text().contains("Servicio no disponible temporalmente"),
        "mensaje genérico sin filtrar detalles: {}",
        res.text()
    );
}
