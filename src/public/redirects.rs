//! Invariantes de URL públicas: normalización de barra final (301) y lookup
//! de la tabla `redirects` antes del 404.

use std::sync::Arc;

use axum::{
    body::Body,
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sqlx::SqlitePool;

use crate::web::AppState;

use super::handlers::render_public_404;

/// Devuelve true si la ruta está exenta de normalización de barra final.
pub fn is_exempt(path: &str) -> bool {
    if path.starts_with("/api") || path.starts_with("/admin") {
        return true;
    }
    // Endpoints operativos/estáticos bien conocidos sin barra final.
    if path == "/health" {
        return true;
    }
    // Extensión de fichero: el último segmento contiene un '.'
    let last = path.rsplit('/').next().unwrap_or(path);
    last.contains('.')
}

/// Normaliza una ruta añadiendo barra final si procede (sin tocar query).
pub fn normalize_trailing_slash(path: &str) -> Option<String> {
    if path == "/" || path.is_empty() {
        return None;
    }
    if is_exempt(path) {
        return None;
    }
    if path.ends_with('/') {
        return None;
    }
    Some(format!("{path}/"))
}

/// Middleware: redirige 301 a la versión con barra final para rutas públicas.
/// Preserva la query string. Se aplica solo al router público.
pub async fn trailing_slash_middleware(request: Request<Body>, next: Next) -> Response {
    let path = request.uri().path().to_string();
    if let Some(normalized) = normalize_trailing_slash(&path) {
        let location = match request.uri().query() {
            Some(q) if !q.is_empty() => format!("{normalized}?{q}"),
            _ => normalized,
        };
        return Response::builder()
            .status(StatusCode::MOVED_PERMANENTLY)
            .header(axum::http::header::LOCATION, location)
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::MOVED_PERMANENTLY.into_response());
    }
    next.run(request).await
}

#[derive(Debug, Clone)]
pub struct RedirectRow {
    pub to_path: String,
    pub status_code: i64,
}

/// Busca un redirect por `from_path`. Prueba la ruta tal cual y su forma
/// normalizada con barra final (para resolver entradas guardadas con o sin /).
pub async fn lookup_redirect(pool: &SqlitePool, path: &str) -> Option<RedirectRow> {
    // candidatos: tal cual, con barra, sin barra
    let mut candidates: Vec<String> = Vec::with_capacity(3);
    candidates.push(path.to_string());
    if path.ends_with('/') {
        if path.len() > 1 {
            candidates.push(path.trim_end_matches('/').to_string());
        }
    } else if !is_exempt(path) {
        candidates.push(format!("{path}/"));
    }
    for cand in candidates {
        let row = sqlx::query_as::<_, (String, i64)>(
            "SELECT to_path, status_code FROM redirects WHERE from_path = ? LIMIT 1",
        )
        .bind(&cand)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten();
        if let Some((to_path, status_code)) = row {
            return Some(RedirectRow {
                to_path,
                status_code,
            });
        }
    }
    None
}

fn status_from_code(code: i64) -> StatusCode {
    match code {
        301 => StatusCode::MOVED_PERMANENTLY,
        302 => StatusCode::FOUND,
        307 => StatusCode::TEMPORARY_REDIRECT,
        308 => StatusCode::PERMANENT_REDIRECT,
        _ => StatusCode::MOVED_PERMANENTLY,
    }
}

/// Destino válido para redirect: solo path relativo del mismo sitio.
/// Reglas: debe empezar por `/` y NO por `//` (rechaza protocol-relative y externos).
fn is_safe_redirect_target(to_path: &str) -> bool {
    let t = to_path.trim();
    if !t.starts_with('/') || t.starts_with("//") {
        return false;
    }
    // Bloquea inyección de cabeceras (CR/LF) y trucos con backslash en el host (/\evil.com).
    if t.contains('\r') || t.contains('\n') || t.starts_with("/\\") {
        return false;
    }
    true
}

/// Normaliza un path para comparar origen/destino (añade barra final cuando aplica).
fn normalize_for_compare(path: &str) -> String {
    if path == "/" || path.is_empty() {
        return "/".to_string();
    }
    if is_exempt(path) {
        return path.to_string();
    }
    if path.ends_with('/') {
        path.to_string()
    } else {
        format!("{path}/")
    }
}

/// True si origen y destino resuelven al mismo path (self-loop).
fn is_self_loop(from_path: &str, to_path: &str) -> bool {
    normalize_for_compare(from_path) == normalize_for_compare(to_path)
}

/// Fallback del router público: consulta `redirects` y si no hay, 404 renderizada.
pub async fn public_fallback(
    State(state): State<Arc<AppState>>,
    request: Request<Body>,
) -> Response {
    let path = request.uri().path().to_string();
    // Solo actuar sobre rutas públicas (defensa extra; /admin no debería llegar aquí).
    if path.starts_with("/admin") {
        return StatusCode::NOT_FOUND.into_response();
    }
    // No aplicar lookup a /api (exento); devolver 404 JSON/plano simple.
    if path.starts_with("/api") {
        return (StatusCode::NOT_FOUND, "Not Found").into_response();
    }

    if let Some(row) = lookup_redirect(&state.db.read_pool, &path).await {
        // Seguridad: solo destinos relativos del mismo sitio, sin self-loop.
        // Destino inválido => tratar como no encontrado (404).
        if is_safe_redirect_target(&row.to_path) && !is_self_loop(&path, &row.to_path) {
            let status = status_from_code(row.status_code);
            return Response::builder()
                .status(status)
                .header(axum::http::header::LOCATION, row.to_path)
                .body(Body::empty())
                .unwrap_or_else(|_| status.into_response());
        }
        // caída controlada a 404
    }

    render_public_404(&state, &path)
}
