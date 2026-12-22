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
///
/// `mcp_path` es el `http_path` efectivo del endpoint MCP (configurable en
/// caliente). Cuando se pasa, se exime exactamente ese path además del `/mcp`
/// por defecto, evitando que un path custom reciba un 301 de barra final.
pub fn is_exempt_with_mcp(path: &str, mcp_path: Option<&str>) -> bool {
    if path.starts_with("/api") || path.starts_with("/admin") {
        return true;
    }
    // Endpoints operativos/estáticos bien conocidos sin barra final.
    // `/mcp` es el endpoint operativo MCP por defecto: sin la feature `mcp`
    // debe responder 404 vía el fallback público, no un 301 a `/mcp/`.
    // `/health` y `/health/` están exentos de normalización de barra final.
    // `/inbox` es el endpoint ActivityPub (POST) y no debe redirigirse.
    if path == "/health"
        || path == "/health/"
        || path == "/mcp"
        || path == "/inbox"
        || path == "/inbox/"
    {
        return true;
    }
    // Exención dinámica del path MCP configurado (p. ej. `/mcp-alt`).
    if let Some(configured) = mcp_path {
        let configured = configured.trim();
        if configured.len() > 1 && configured.starts_with('/') && path == configured {
            return true;
        }
    }
    // Extensión de fichero: el último segmento contiene un '.'
    let last = path.rsplit('/').next().unwrap_or(path);
    last.contains('.')
}

/// Devuelve true si la ruta está exenta de normalización de barra final.
pub fn is_exempt(path: &str) -> bool {
    is_exempt_with_mcp(path, None)
}

/// Normaliza una ruta añadiendo barra final si procede (sin tocar query).
pub fn normalize_trailing_slash_with_mcp(path: &str, mcp_path: Option<&str>) -> Option<String> {
    if path == "/" || path.is_empty() {
        return None;
    }
    if is_exempt_with_mcp(path, mcp_path) {
        return None;
    }
    if path.ends_with('/') {
        return None;
    }
    Some(format!("{path}/"))
}

/// Middleware: redirige 301 a la versión con barra final para rutas públicas.
/// Preserva la query string. Se aplica solo al router público.
///
/// Lee el `mcp.http_path` vivo para eximir dinámicamente el endpoint MCP
/// aunque esté configurado en una ruta distinta de `/mcp`.
pub async fn trailing_slash_middleware(
    State(state): State<Arc<AppState>>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path().to_string();
    let mcp_path = state.settings.get().mcp.http_path.clone();
    if let Some(normalized) = normalize_trailing_slash_with_mcp(&path, Some(&mcp_path)) {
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
/// Lookup case-sensitive (política fijada con tests): `/A/` y `/a/` son origins distintos.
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

/// Convierte un código de redirect numérico al `StatusCode` HTTP correspondiente.
pub fn status_from_code(code: i64) -> StatusCode {
    match code {
        301 => StatusCode::MOVED_PERMANENTLY,
        302 => StatusCode::FOUND,
        307 => StatusCode::TEMPORARY_REDIRECT,
        308 => StatusCode::PERMANENT_REDIRECT,
        _ => StatusCode::MOVED_PERMANENTLY,
    }
}

/// Decodifica `%XX` (hex insensible a mayúsculas) a bytes. Secuencias `%`
/// malformadas se conservan literales; nunca falla.
fn percent_decode_once(input: &[u8]) -> Vec<u8> {
    fn hex_val(b: u8) -> Option<u8> {
        match b {
            b'0'..=b'9' => Some(b - b'0'),
            b'a'..=b'f' => Some(b - b'a' + 10),
            b'A'..=b'F' => Some(b - b'A' + 10),
            _ => None,
        }
    }
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        if input[i] == b'%' && i + 2 < input.len() {
            if let (Some(hi), Some(lo)) = (hex_val(input[i + 1]), hex_val(input[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(input[i]);
        i += 1;
    }
    out
}

/// Decodifica repetidamente (máx. 3 pasadas, para `/%252f…`) y devuelve los
/// bytes resultantes para inspeccionar la posición de autoridad.
fn percent_decode_repeated(input: &[u8]) -> Vec<u8> {
    let mut cur = input.to_vec();
    for _ in 0..3 {
        let next = percent_decode_once(&cur);
        if next == cur {
            break;
        }
        cur = next;
    }
    cur
}

/// Middleware de redirects (Fase 4).
/// Prioridad: redirect series-specific → redirect global → normalización de barra final.
/// Exime /api, /admin, /mcp (configurable), /health y ficheros con extensión.
/// Si la resolución de patrón no produce destino (ej. episodio inexistente), continúa al siguiente handler.
pub async fn redirect_middleware(
    State(state): State<Arc<AppState>>,
    request: Request<Body>,
    next: Next,
) -> Response {
    let path = request.uri().path().to_string();
    let mcp_path = state.settings.get().mcp.http_path.clone();

    // Exenciones: no aplicar redirects ni normalización aquí para rutas exentas.
    if is_exempt_with_mcp(&path, Some(&mcp_path)) {
        return next.run(request).await;
    }

    // 1+2. Resolver redirects con prioridad series-specific → global (DB-aware, soporta patrones).
    let entries = match crate::content::redirect_repo::list(&state.db.read_pool, None).await {
        Ok(e) => e,
        Err(_) => {
            // En caso de error de DB, no bloquear la request; continuar.
            return next.run(request).await;
        }
    };

    match crate::content::redirect_repo::resolve_redirect_with_db(
        &state.db.read_pool,
        &entries,
        &path,
    )
    .await
    {
        Ok(Some(resolved)) => {
            if is_safe_redirect_target(&resolved.to_path) && !is_self_loop(&path, &resolved.to_path)
            {
                let _ = crate::content::redirect_repo::record_hit(
                    &state.db.write_pool,
                    &resolved.redirect_id,
                )
                .await;
                let status = status_from_code(resolved.status_code);
                return Response::builder()
                    .status(status)
                    .header(axum::http::header::LOCATION, resolved.to_path)
                    .body(Body::empty())
                    .unwrap_or_else(|_| status.into_response());
            }
            // Destino inseguro o self-loop: caer a 404 vía siguiente handler.
        }
        Ok(None) => {
            // Sin redirect: continuar (trailing slash / handler / 404).
        }
        Err(_) => {
            // Error de resolución: continuar sin bloquear.
        }
    }

    // 3. Normalización de barra final (301) antes del 404 / siguiente handler.
    if let Some(normalized) = normalize_trailing_slash_with_mcp(&path, Some(&mcp_path)) {
        // Antes de normalizar, reintentar resolución con la forma normalizada (tolerancia).
        // Esto preserva redirects guardados con/sin slash.
        let normalized_lookup = crate::content::redirect_repo::resolve_redirect_with_db(
            &state.db.read_pool,
            &entries,
            &normalized,
        )
        .await
        .unwrap_or_default();
        if let Some(resolved) = normalized_lookup {
            if is_safe_redirect_target(&resolved.to_path) && !is_self_loop(&path, &resolved.to_path)
            {
                let _ = crate::content::redirect_repo::record_hit(
                    &state.db.write_pool,
                    &resolved.redirect_id,
                )
                .await;
                let status = status_from_code(resolved.status_code);
                return Response::builder()
                    .status(status)
                    .header(axum::http::header::LOCATION, resolved.to_path)
                    .body(Body::empty())
                    .unwrap_or_else(|_| status.into_response());
            }
        }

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

/// Destino válido para redirect: solo path relativo del mismo sitio.
/// Reglas: debe empezar por `/` y NO por `//` (rechaza protocol-relative y externos).
/// Además rechaza CR/LF y separadores (`/`, `\`), literales o percent-encoded
/// (`%2f`, `%5c`, doble-encoded `%252f`…), en la posición de autoridad
/// (`//evil.com`, `/\evil.com`, `%2f%2f…`): un destino así dejaría de ser
/// same-site tras la decodificación del cliente/proxy.
pub fn is_safe_redirect_target(to_path: &str) -> bool {
    // Rechaza CR/LF en el input original (antes de trim) para evitar bypass por trimming.
    if to_path.as_bytes().contains(&b'\r') || to_path.as_bytes().contains(&b'\n') {
        return false;
    }
    let t = to_path.trim();
    if t.is_empty() {
        return false;
    }
    let decoded = percent_decode_repeated(t.as_bytes());
    // Bloquea inyección de cabeceras (CR/LF literales o encoded) y trucos
    // con separadores en la autoridad, también tras decodificar.
    if decoded.contains(&b'\r') || decoded.contains(&b'\n') {
        return false;
    }
    // Autoridad: tras decodificar debe ser `/x…` — ni `//`, ni `/\`, ni `\…`.
    // (Cubre `/%2f%2fevil.com`, `/%5cevil.com`, `%2f%2f…`, `/%252f…`, etc.)
    if decoded.len() < 2 || decoded[0] != b'/' {
        // Permitir "/" exacto
        if decoded == b"/" {
            return true;
        }
        return false;
    }
    if matches!(decoded[1], b'/' | b'\\') {
        return false;
    }
    // El destino tal cual debe seguir siendo un path absoluto same-site:
    // empieza por `/` y no por `//` ni `/\`.
    if !t.starts_with('/') || t.starts_with("//") || t.starts_with("/\\") {
        return false;
    }
    true
}

/// Normaliza un path para comparar origen/destino (añade barra final cuando aplica).
pub fn normalize_for_compare(path: &str) -> String {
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
/// Política case-sensitivity: la comparación es case-insensitive sobre el path
/// normalizado (seguridad: bloquea `/A/` -> `/a/`), aunque origins se almacenan
/// y buscan case-sensitive en BD (`UNIQUE(from_path)` + `lookup_redirect`).
pub fn is_self_loop(from_path: &str, to_path: &str) -> bool {
    normalize_for_compare(from_path).to_lowercase() == normalize_for_compare(to_path).to_lowercase()
}

/// Extrae el slug de una ruta `/<slug>.xml` (un solo segmento). Devuelve `None`
/// si no encaja el patrón.
fn series_feed_slug(path: &str) -> Option<&str> {
    if !path.starts_with('/') || !path.ends_with(".xml") {
        return None;
    }
    let rest = &path[1..]; // sin '/' inicial
    if rest.contains('/') {
        return None;
    }
    let slug = rest.strip_suffix(".xml")?;
    if slug.is_empty() {
        return None;
    }
    Some(slug)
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

    // Feed de podcast por serie: /<slug>.xml (rutas literales como /feed.xml
    // se resuelven antes por el router y no llegan aquí).
    if let Some(slug) = series_feed_slug(&path) {
        if let Some(resp) = super::sitemap::series_podcast_feed(&state, slug).await {
            return resp;
        }
        // Si no existe/no es podcast publicado, cae a redirects/404.
    }

    // Última defensa: consultar redirects (DB-aware, soporta patrones) antes del 404.
    if let Ok(entries) = crate::content::redirect_repo::list(&state.db.read_pool, None).await {
        if let Ok(Some(resolved)) = crate::content::redirect_repo::resolve_redirect_with_db(
            &state.db.read_pool,
            &entries,
            &path,
        )
        .await
        {
            if is_safe_redirect_target(&resolved.to_path) && !is_self_loop(&path, &resolved.to_path)
            {
                let _ = crate::content::redirect_repo::record_hit(
                    &state.db.write_pool,
                    &resolved.redirect_id,
                )
                .await;
                let status = status_from_code(resolved.status_code);
                return Response::builder()
                    .status(status)
                    .header(axum::http::header::LOCATION, resolved.to_path)
                    .body(Body::empty())
                    .unwrap_or_else(|_| status.into_response());
            }
        }
    }

    render_public_404(&state, &path).await
}
