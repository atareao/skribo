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
        let status = status_from_code(row.status_code);
        return Response::builder()
            .status(status)
            .header(axum::http::header::LOCATION, row.to_path)
            .body(Body::empty())
            .unwrap_or_else(|_| status.into_response());
    }

    render_public_404(&state, &path)
}
