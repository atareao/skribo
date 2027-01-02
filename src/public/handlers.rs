//! Handlers HTTP públicos. Lecturas por read_pool vía `public::db`.
//! Solo se renderiza contenido `published` + `public`; resto → 404 renderizada.

use std::sync::Arc;

use axum::{
    extract::{ConnectInfo, Form, Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::net::SocketAddr;

use chrono::Datelike;

use crate::config::settings::RuntimeConfig;
use crate::content::comment_repo::{self, NewComment};
use crate::events::comment::Event;
use crate::markdown::render_markdown;
use crate::models::comment::CommentStatus;
use crate::models::EpisodeStatus;
use crate::web::AppState;

use super::seo;
use super::templates::{render_template, PublicAssets};
use tracing::warn;

#[derive(Debug, Deserialize)]
pub struct PageQuery {
    pub page: Option<i64>,
    /// Podcast: filtro de temporada (`?season=N`). Se parsea a mano: los
    /// valores no numéricos caen en la temporada por defecto (no 400).
    pub season: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
    #[allow(dead_code)]
    pub page: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CommentForm {
    pub author_name: String,
    pub author_email: Option<String>,
    pub author_url: Option<String>,
    pub content_md: String,
    pub parent_id: Option<i64>,
    /// Honeypot anti-spam: campo oculto que los bots rellenan y los
    /// humanos nunca ven. Si viene relleno, el comentario se descarta en
    /// silencio (mismo flujo de éxito que uno válido).
    pub website: Option<String>,
}

pub fn register_public_routes(router: Router<Arc<AppState>>) -> Router<Arc<AppState>> {
    router
        .route("/", get(home))
        .route("/search/", get(search_page))
        .route("/static/{*path}", get(serve_static))
        .route("/media/{*path}", get(serve_media))
        // URLs legacy de WordPress preservadas (requisito duro de migración).
        .route("/wp-content/uploads/{*path}", get(serve_legacy_uploads))
        // Archive /blog/ de TODOS los posts (D1=1b, paridad real). Las rutas
        // estáticas ganan a los resolvers dinámicos /{slug}/ y
        // /{series_slug}/page/{n}/ por especificidad (matchbox): /blog/ tiene
        // más literales que /{slug}/, y /blog/page/{page}/ más que
        // /{series_slug}/page/{page}/.
        .route("/blog/", get(blog_archive))
        .route("/blog/page/{page}/", get(blog_archive_paged))
        // Model B routes (lowest priority):
        // Single segment: series or page resolver (series → page → redirects → 404).
        .route("/{slug}/", get(series_or_page_detail))
        // Two segments: episode detail resolver (number-first, then slug).
        .route("/{series_slug}/{identifier}/", get(episode_detail_public))
        .route(
            "/{series_slug}/{identifier}/comments/",
            post(create_comment_public),
        )
        // Tres segmentos: paginación estilo WordPress (/{slug}/page/{n}/).
        .route("/{series_slug}/page/{page}/", get(series_page_detail))
}

/// Contexto SEO global común a todas las páginas públicas (issue #60):
/// título compuesto con la plantilla configurada, metas de verificación
/// (solo tokens válidos) y script de Umami (solo si está activado y es válido).
struct SeoContext {
    full_title: String,
    google_site_verification: String,
    bing_site_verification: String,
    umami_script_url: String,
    umami_website_id: String,
}

fn seo_context(cfg: &RuntimeConfig, page_title: &str) -> SeoContext {
    let umami_active = cfg.umami.enabled
        && seo::is_valid_umami_script_url(&cfg.umami.script_url)
        && !cfg.umami.website_id.trim().is_empty();
    SeoContext {
        full_title: seo::compose_title(
            &cfg.seo.title_template,
            page_title,
            &cfg.general.site_title,
        ),
        google_site_verification: if seo::is_valid_verification_token(
            &cfg.seo.google_site_verification,
        ) {
            cfg.seo.google_site_verification.clone()
        } else {
            String::new()
        },
        bing_site_verification: if seo::is_valid_verification_token(&cfg.seo.bing_site_verification)
        {
            cfg.seo.bing_site_verification.clone()
        } else {
            String::new()
        },
        umami_script_url: if umami_active {
            cfg.umami.script_url.clone()
        } else {
            String::new()
        },
        umami_website_id: if umami_active {
            cfg.umami.website_id.clone()
        } else {
            String::new()
        },
    }
}
fn html_response(body: String, status: StatusCode) -> Response {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
        .body(axum::body::Body::from(body))
        .unwrap_or_else(|_| Response::new(axum::body::Body::empty()))
}

async fn render_404(state: &Arc<AppState>, _path: &str) -> Response {
    let cfg = state.settings.get();
    // No reflejamos el path de la request en canonical/atributos: evita inyección
    // reflejada en 404 y evita canonicalizar URLs inexistentes.
    let canonical = seo::canonical_for(&cfg.general.site_url, "/");
    let seo_ctx = seo_context(&cfg, "No encontrado");
    let css_href = crate::css::active_href(&state.db.read_pool).await;
    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": "No encontrado",
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": cfg.general.site_description,
        "canonical": canonical,
        "og_type": "website",
        "og_title": "No encontrado",
        "og_description": cfg.general.site_description,
        "json_ld": "",
        "robots_noindex": false,
        "css_active_href": css_href,
    });
    match render_template(&state.templates.get(), "404.html", &ctx) {
        Ok(body) => html_response(body, StatusCode::NOT_FOUND),
        Err(_) => html_response(
            "<!DOCTYPE html><html lang=\"es\"><head><title>404</title></head><body><h1>404 — Página no encontrada</h1></body></html>".to_string(),
            StatusCode::NOT_FOUND,
        ),
    }
}

/// 404 pública renderizada (usada por el fallback del router público).
pub async fn render_public_404(state: &Arc<AppState>, path: &str) -> Response {
    render_404(state, path).await
}

async fn error_response(
    state: &Arc<AppState>,
    path: &str,
    err: &crate::error::AppError,
) -> Response {
    tracing::warn!(error = %err, path, "public handler error");
    if matches!(err, crate::error::AppError::NotFound(_)) {
        return render_404(state, path).await;
    }
    (StatusCode::INTERNAL_SERVER_ERROR, "Error interno").into_response()
}

// ── Home ────────────────────────────────────────────────────────────────────

pub async fn home(State(state): State<Arc<AppState>>) -> Response {
    let cfg = state.settings.get();
    // El real de atareao.es muestra exactamente 2 publicaciones en «Lo último».
    let limit = 2;

    let recent =
        match crate::content::episode_repo::list_recent_published(&state.db.read_pool, limit, 0)
            .await
        {
            Ok(v) => v,
            Err(e) => return error_response(&state, "/", &e).await,
        };

    let canonical = seo::canonical_for(&cfg.general.site_url, "/");
    // Las 2 recientes reutilizan la card real de /blog/ (markup
    // podcast-archive-layout) para que la portada cuadre con el real.
    let cards: Vec<Value> = recent
        .items
        .iter()
        .map(|e| blog_card(e, &state.config.media_dir))
        .collect();

    let seo_ctx = seo_context(&cfg, "");
    let css_href = crate::css::active_href(&state.db.read_pool).await;
    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": cfg.general.site_title,
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": cfg.general.site_description,
        "canonical": canonical,
        "og_type": "website",
        "og_title": cfg.general.site_title,
        "og_description": cfg.general.site_description,
        "json_ld": "",
        "robots_noindex": false,
        "css_active_href": css_href,
        "main_class": "front-init",
        "episodes": cards,
    });

    match render_template(&state.templates.get(), "home.html", &ctx) {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(&state, "/", &e).await,
    }
}

/// Reserved single-segment slugs that must never be resolved as series/page via the generic handler.
/// These are handled by specific routes (/post/{slug}/, /page/{slug}/, /search/, etc.),
/// the admin SPA, or are WordPress-import artifacts (wp_global_styles / wp_navigation)
/// that must 404. `software` is intentionally NOT reserved: /software/ is a real card
/// archive (parity with atareao.es).
fn is_reserved_slug(slug: &str) -> bool {
    matches!(
        slug,
        "page"
            | "post"
            | "note"
            | "tutorial"
            | "category"
            | "tag"
            | "series"
            | "search"
            | "static"
            | "media"
            | "admin"
            | "mcp"
            | "api"
            | "health"
            | "inbox"
            | "sitemap.xml"
            | "sitemap"
            | "robots.txt"
            | "feed.xml"
            | "atom.xml"
            | "wp_global_styles"
            | "wp_navigation"
    )
}

fn url_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// Build a short, HTML-escaped snippet around the first case-insensitive match
/// of any query term, wrapping all term occurrences in <mark>...</mark>.
fn highlight_snippet(text: &str, query: &str, max_len: usize) -> String {
    let normalized: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.is_empty() {
        return String::new();
    }
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|t| t.to_lowercase())
        .filter(|t| !t.is_empty())
        .collect();
    let lower = normalized.to_lowercase();

    // Find earliest match position (byte index in lower/normalized; both ASCII-lowercased safe for boundary via char indices)
    let mut first_match: Option<usize> = None;
    for term in &terms {
        if term.is_empty() {
            continue;
        }
        if let Some(pos) = lower.find(term.as_str()) {
            first_match = Some(match first_match {
                Some(cur) => cur.min(pos),
                None => pos,
            });
        }
    }

    // Determine window as char indices
    let chars: Vec<char> = normalized.chars().collect();
    let total = chars.len();
    let (start_char, end_char) = if let Some(byte_pos) = first_match {
        // convert byte_pos in normalized to char index
        let mut char_idx = 0usize;
        let mut b = 0usize;
        for (i, ch) in normalized.chars().enumerate() {
            if b >= byte_pos {
                char_idx = i;
                break;
            }
            b += ch.len_utf8();
            char_idx = i + 1;
        }
        let context = max_len / 2;
        let start = char_idx.saturating_sub(context);
        let end = (start + max_len).min(total);
        let start = if end == total {
            end.saturating_sub(max_len)
        } else {
            start
        };
        (start, end)
    } else {
        (0, total.min(max_len))
    };

    let window: String = chars[start_char..end_char].iter().collect();
    let window_lower = window.to_lowercase();

    // Collect match ranges (char indices in window) for all terms
    let mut marked: Vec<bool> = vec![false; window.chars().count()];
    let window_chars: Vec<char> = window.chars().collect();
    for term in &terms {
        if term.is_empty() {
            continue;
        }
        let term_chars: Vec<char> = term.chars().collect();
        let tlen = term_chars.len();
        if tlen == 0 || tlen > window_chars.len() {
            continue;
        }
        // search by char positions
        let wl: Vec<char> = window_lower.chars().collect();
        let mut i = 0usize;
        while i + tlen <= wl.len() {
            if wl[i..i + tlen] == term_chars[..] {
                for m in marked.iter_mut().skip(i).take(tlen) {
                    *m = true;
                }
                i += tlen;
            } else {
                i += 1;
            }
        }
    }

    let mut out = String::new();
    if start_char > 0 {
        out.push('…');
    }
    let mut in_mark = false;
    for (i, ch) in window_chars.iter().enumerate() {
        let should_mark = marked.get(i).copied().unwrap_or(false);
        if should_mark && !in_mark {
            out.push_str("<mark>");
            in_mark = true;
        } else if !should_mark && in_mark {
            out.push_str("</mark>");
            in_mark = false;
        }
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(*ch),
        }
    }
    if in_mark {
        out.push_str("</mark>");
    }
    if end_char < total {
        out.push('…');
    }
    out
}

// ── Búsqueda ────────────────────────────────────────────────────────────────

pub async fn search_page(
    State(state): State<Arc<AppState>>,
    Query(q): Query<SearchQuery>,
) -> Response {
    let query = q.q.clone().unwrap_or_default();
    let cfg = state.settings.get();
    let canonical = seo::canonical_for(&cfg.general.site_url, "/search/");
    let seo_ctx = seo_context(&cfg, "Buscar");
    let css_href = crate::css::active_href(&state.db.read_pool).await;
    let page_num = q.page.unwrap_or(1).max(1);
    let per_page: i64 = 10;
    let qtrim = query.trim().to_string();

    if qtrim.is_empty() {
        let ctx = json!({
            "site_name": cfg.general.site_title,
            "site_description": cfg.general.site_description,
            "page_title": "Buscar",
            "full_title": seo_ctx.full_title,
            "google_site_verification": seo_ctx.google_site_verification,
            "bing_site_verification": seo_ctx.bing_site_verification,
            "umami_script_url": seo_ctx.umami_script_url,
            "umami_website_id": seo_ctx.umami_website_id,
            "meta_description": cfg.general.site_description,
            "canonical": canonical,
            "og_type": "website",
            "og_title": "Buscar",
            "og_description": cfg.general.site_description,
            "json_ld": "",
            "robots_noindex": false,
            "css_active_href": css_href,
            "query": "",
            "results": [],
            "page": 1,
            "total_pages": 0,
            "has_prev": false,
            "has_next": false,
            "prev_url": null,
            "next_url": null,
        });
        return match render_template(&state.templates.get(), "search.html", &ctx) {
            Ok(body) => html_response(body, StatusCode::OK),
            Err(e) => error_response(&state, "/search/", &e).await,
        };
    }

    // Over-fetch then filter/paginate in handler because search_fts does not
    // filter by status and the repo API must not be modified (T2.4 constraint).
    let fetched = match crate::content::repos::search_fts_episode(
        &state.db.read_pool,
        &qtrim,
        0,
        500,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => return error_response(&state, "/search/", &e).await,
    };

    let published: Vec<_> = fetched
        .items
        .into_iter()
        .filter(|h| h.episode.status == EpisodeStatus::Published)
        .collect();
    let total = published.len() as i64;
    let total_pages = ((total + per_page - 1) / per_page).max(1);
    let page_num = page_num.min(total_pages);
    let offset = (page_num - 1) * per_page;
    let media_dir = &state.config.media_dir;
    let page_items: Vec<Value> = published
        .into_iter()
        .skip(offset as usize)
        .take(per_page as usize)
        .map(|h| {
            let url = crate::public::urls::episode_public_url(
                &h.series_slug,
                &h.episode.slug,
                h.episode.number,
            );
            let source = h
                .episode
                .excerpt
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| h.episode.content_md.clone());
            let snippet = highlight_snippet(&source, &qtrim, 160);
            json!({
                "id": h.episode.id,
                "title": h.episode.title,
                "url": url,
                "snippet": snippet,
                "series_title": h.series_title,
                "series_slug": h.series_slug,
                "series_type": h.r#type,
                "published_at_display": format_date_weekday(h.episode.published_at),
                "thumb_url": thumb_sized(h.episode.featured_image_url.as_deref(), media_dir, 120),
            })
        })
        .collect();

    let has_prev = page_num > 1;
    let has_next = page_num < total_pages;
    let qenc = url_encode_component(&qtrim);
    let prev_url = if has_prev {
        Some(format!("/search/?q={}&page={}", qenc, page_num - 1))
    } else {
        None
    };
    let next_url = if has_next {
        Some(format!("/search/?q={}&page={}", qenc, page_num + 1))
    } else {
        None
    };
    let page_numbers = pagination_items_with(page_num, total_pages, |p| {
        if p <= 1 {
            format!("/search/?q={qenc}")
        } else {
            format!("/search/?q={qenc}&page={p}")
        }
    });

    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": "Buscar",
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": cfg.general.site_description,
        "canonical": canonical,
        "og_type": "website",
        "og_title": "Buscar",
        "og_description": cfg.general.site_description,
        "json_ld": "",
        "robots_noindex": false,
        "css_active_href": css_href,
        "query": query,
        "results": page_items,
        "page": page_num,
        "total_pages": total_pages,
        "total": total,
        "has_prev": has_prev,
        "has_next": has_next,
        "prev_url": prev_url,
        "next_url": next_url,
        "page_numbers": page_numbers,
        "main_class": "post-type-archive-search",
    });
    match render_template(&state.templates.get(), "search.html", &ctx) {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(&state, "/search/", &e).await,
    }
}

// ── Series / Episode / Page (new model, Fase 3) ─────────────────────────────

const MESES_ES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

/// Fecha legible en español, como atareao.es: "7 de diciembre de 2026".
fn format_date_display(dt: Option<chrono::DateTime<chrono::Utc>>) -> String {
    match dt {
        Some(d) => {
            let mes = MESES_ES[(d.month0() as usize).min(11)];
            format!("{} de {} de {}", d.day(), mes, d.format("%Y"))
        }
        None => String::new(),
    }
}

/// Fecha con día de la semana, como el real de atareao.es:
/// «lunes, 28 de diciembre de 2026» (chrono %A viene en inglés).
const DIAS_ES: [&str; 7] = [
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
    "domingo",
];

fn weekday_date(d: chrono::DateTime<chrono::Utc>, pad_day: bool) -> String {
    let dia = DIAS_ES[d.weekday().num_days_from_monday() as usize];
    let mes = MESES_ES[(d.month0() as usize).min(11)];
    if pad_day {
        format!("{dia}, {:02} de {} de {}", d.day(), mes, d.format("%Y"))
    } else {
        format!("{dia}, {} de {} de {}", d.day(), mes, d.format("%Y"))
    }
}

fn format_date_weekday(dt: Option<chrono::DateTime<chrono::Utc>>) -> String {
    dt.map(|d| weekday_date(d, false)).unwrap_or_default()
}

/// Fecha con día de la semana y día con cero inicial, como el meta y los
/// comentarios del detalle real: «jueves, 01 de octubre de 2026». El real
/// cerna el día con cero en esas zonas; el listado conserva
/// `format_date_weekday` (sin cero).
fn format_date_weekday_padded(dt: Option<chrono::DateTime<chrono::Utc>>) -> String {
    dt.map(|d| weekday_date(d, true)).unwrap_or_default()
}

/// Duración "HH:MM:SS" con ceros iniciales, como el detalle real de
/// atareao.es: 1425 s → "00:23:45", 3725 s → "01:02:05". None/0 → vacío
/// (el span no se renderiza).
fn format_duration_display(seconds: Option<i32>) -> String {
    match seconds.filter(|s| *s > 0) {
        Some(s) => format!("{:02}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60),
        None => String::new(),
    }
}

/// URL de paginación estilo WordPress: página 1 → base de la serie; página
/// N → `/{slug}/page/{N}/` (paridad de URLs con la instalación original).
fn page_url(base: &str, p: i64) -> String {
    if p <= 1 {
        base.to_string()
    } else {
        format!("{base}page/{p}/")
    }
}

/// 301 Moved Permanently manual: `axum::response::Redirect::permanent` emite
/// 308, y la paridad de URLs (y los tests) exigen 301. Mismo patrón que el
/// trailing_slash_middleware de redirects.rs.
fn permanent_redirect(location: String) -> Response {
    Response::builder()
        .status(StatusCode::MOVED_PERMANENTLY)
        .header(axum::http::header::LOCATION, location)
        .body(axum::body::Body::empty())
        .unwrap_or_else(|_| StatusCode::MOVED_PERMANENTLY.into_response())
}

/// URL de paginación con temporada (paridad real atareao.es): página 1 → base
/// con `?season=N`; página N → `/{slug}/page/{N}/?season={N}`.
fn page_url_season(base: &str, p: i64, season: i16) -> String {
    if p <= 1 {
        format!("{base}?season={season}")
    } else {
        format!("{base}page/{p}/?season={season}")
    }
}

/// Paginación numerada estilo WordPress: `1 … ventana(±2) … última` con
/// puntos cuando hay hueco. Cada ítem: {num, url, current?} o {dots: true}.
/// `season` Some → URLs con `?season` (podcast); None → URLs planas.
fn pagination_items(page: i64, total_pages: i64, path: &str, season: Option<i16>) -> Vec<Value> {
    let url = |p: i64| match season {
        Some(s) => page_url_season(path, p, s),
        None => page_url(path, p),
    };
    pagination_items_with(page, total_pages, url)
}

/// Ventana de paginación numerada (1 … [page-2..page+2] … total) con la URL
/// de cada página construida por `url`. `pagination_items` la usa con URLs de
/// ruta (`/page/N/`); la búsqueda la reutiliza con URLs de query
/// (`/search/?q=…&page=N`).
fn pagination_items_with<F>(page: i64, total_pages: i64, url: F) -> Vec<Value>
where
    F: Fn(i64) -> String,
{
    let mut out = Vec::new();
    if total_pages <= 1 {
        return out;
    }
    let start = (page - 2).max(1);
    let end = (page + 2).min(total_pages);
    if start > 1 {
        out.push(json!({"num": 1, "url": url(1)}));
        if start > 2 {
            out.push(json!({"dots": true}));
        }
    }
    for p in start..=end {
        out.push(json!({"num": p, "url": url(p), "current": p == page}));
    }
    if end < total_pages {
        if end < total_pages - 1 {
            out.push(json!({"dots": true}));
        }
        out.push(json!({"num": total_pages, "url": url(total_pages)}));
    }
    out
}

fn episode_card(series_slug: &str, ep: &crate::models::episode::Episode) -> Value {
    json!({
        "title": ep.title,
        "slug": ep.slug,
        "number": ep.number,
        "season": ep.season,
        "summary": ep.excerpt,
        "url": crate::public::urls::episode_public_url(series_slug, &ep.slug, ep.number),
        "published_at": ep.published_at,
        "published_at_display": format_date_display(ep.published_at),
        // Imagen destacada (import WXR / backfill): URL legacy
        // /wp-content/uploads/...; Null → la tarjeta se renderiza sin figura.
        "image_url": ep.featured_image_url,
        "updated_at": ep.updated_at,
    })
}

/// ¿Serie de tipo podcast? (rama de listado con paridad atareao.es real).
fn is_podcast_series(series: &crate::models::series::Series) -> bool {
    matches!(series.r#type, crate::models::series::SeriesType::Podcast)
}

/// Resuelve la temporada de un query podcast: número válido que existe en la
/// serie → `Some(n)`; inexistente/no numérico/ausente → `None` (el llamador
/// usa la temporada más reciente).
async fn resolve_podcast_season(
    state: &Arc<AppState>,
    series_id: i64,
    q: Option<&str>,
) -> Option<i16> {
    let n: i16 = q?.parse().ok()?;
    let seasons = crate::content::episode_repo::season_counts(&state.db.read_pool, series_id)
        .await
        .ok()?;
    seasons.into_iter().find(|(s, _)| *s == n).map(|(s, _)| s)
}

/// Deriva la ruta relativa de la variante `-WxH` de una URL legacy:
/// `YYYY/MM/name-1200x1200.jpg` → `YYYY/MM/name-{size}x{size}.jpg` (elimina un
/// sufijo -WxH existente si lo hay; si no, lo inserta antes de la extensión).
fn derive_thumb_rel(rel: &str, size: u16) -> String {
    let (path_part, ext) = match rel.rsplit_once('.') {
        Some((p, e)) if !p.is_empty() && !e.is_empty() => (p, format!(".{e}")),
        _ => (rel, String::new()),
    };
    let base = match path_part.rsplit_once('-') {
        Some((b, s))
            if !b.is_empty()
                && s.contains('x')
                && s.chars().all(|c| c.is_ascii_digit() || c == 'x') =>
        {
            b.to_string()
        }
        _ => path_part.to_string(),
    };
    format!("{base}-{size}x{size}{ext}")
}

/// Miniatura de tarjeta (`size`x`size`, paridad real): usa la variante `-WxH`
/// si existe en disco; si no, fallback a la URL original. Sin imagen → `None`
/// (tarjeta solo texto). El listado podcast usa 150; el archive `/blog/` usa
/// 120 (las variantes -120x120 abundan mucho más en el media legacy).
fn thumb_sized(url: Option<&str>, media_dir: &std::path::Path, size: u16) -> Option<String> {
    let url = url?;
    let rel = url.strip_prefix("/wp-content/uploads/")?;
    let rel_t = derive_thumb_rel(rel, size);
    let full = crate::media::resolve_media_path(media_dir, &format!("_data/{rel_t}"))?;
    if full.is_file() {
        Some(format!("/wp-content/uploads/{rel_t}"))
    } else {
        Some(url.to_string())
    }
}

/// Tarjeta real del listado podcast (markup atareao-theme v1.30.0): thumb
/// 150 + overlay nº + fecha con día de semana + toggle-player inline.
fn podcast_card(
    series_slug: &str,
    ep: &crate::models::episode::Episode,
    media_dir: &std::path::Path,
) -> Value {
    json!({
        "id": ep.id,
        "number": ep.number,
        "season": ep.season,
        "title": ep.title,
        "url": crate::public::urls::episode_public_url(series_slug, &ep.slug, ep.number),
        "published_at": ep.published_at,
        "published_at_display": format_date_weekday(ep.published_at),
        "image_url": ep.featured_image_url,
        "thumb_url": thumb_sized(ep.featured_image_url.as_deref(), media_dir, 150),
        "summary": ep.excerpt,
        "audio_url": ep.meta.audio.as_ref().map(|a| a.url.trim()).filter(|u| !u.is_empty()),
    })
}

/// Card del archive `/blog/` (markup real `podcast-card` SIN player ni overlay
/// de nº): thumb 120 + título + fecha con día de semana + descripción.
/// `series_type` replica la clase real de la card (type-post / type-podcast /
/// type-show), capturada en /tmp/real-blog200.html.
fn blog_card(
    e: &crate::content::episode_repo::EpisodeWithSeries,
    media_dir: &std::path::Path,
) -> Value {
    let ep = &e.episode;
    json!({
        "id": ep.id,
        "title": ep.title,
        "url": crate::public::urls::episode_public_url(&e.series_slug, &ep.slug, ep.number),
        "series_type": e.r#type,
        "published_at_display": format_date_weekday(ep.published_at),
        "thumb_url": thumb_sized(ep.featured_image_url.as_deref(), media_dir, 120),
        "summary": ep.excerpt,
    })
}

/// Archive `/blog/` (D1=1b): todos los posts publicados cross-serie (podcasts,
/// artículos, software y shows), orden desc por fecha, 6/página, con
/// paginación numerada estilo WordPress. Paridad con el `/blog/` real: grid de
/// cards `posts-grid` (thumb + título + fecha ES + descripción), sin player ni
/// overlay de nº, y cabecera `page-header` con «Blog — N entradas».
const BLOG_PER_PAGE: i64 = 6;

pub async fn blog_archive(State(state): State<Arc<AppState>>) -> Response {
    render_blog_archive(&state, "/blog/", 1).await
}

pub async fn blog_archive_paged(
    State(state): State<Arc<AppState>>,
    Path(page_str): Path<String>,
) -> Response {
    let path = format!("/blog/page/{page_str}/");
    let Ok(page) = page_str.parse::<i64>() else {
        return render_404(&state, &path).await;
    };
    if page < 1 {
        return render_404(&state, &path).await;
    }
    render_blog_archive(&state, &path, page).await
}

async fn render_blog_archive(state: &Arc<AppState>, path: &str, page_req: i64) -> Response {
    let cfg = state.settings.get();
    let per_page = BLOG_PER_PAGE;
    let offset = (page_req - 1).max(0) * per_page;

    // Un solo par de queries (COUNT + lista paginada) cross-serie.
    let page_data = match crate::content::episode_repo::list_recent_published(
        &state.db.read_pool,
        per_page,
        offset,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => return error_response(state, path, &e).await,
    };
    let total = page_data.total;
    let total_pages = ((total + per_page - 1) / per_page).max(1);
    // Página fuera de rango → 404 (paridad WordPress: /blog/page/99999/ no existe).
    if page_req > total_pages {
        return render_404(state, path).await;
    }
    let page = page_req;

    let cards: Vec<Value> = page_data
        .items
        .iter()
        .map(|e| blog_card(e, &state.config.media_dir))
        .collect();

    let has_prev = page > 1;
    let has_next = page < total_pages;
    let pag_base = "/blog/";

    let page_title = if page > 1 {
        format!("Blog - Página {page}")
    } else {
        "Blog".to_string()
    };
    let meta_description = format!("{} entradas del blog de {}", total, cfg.general.site_title);
    let canonical = seo::canonical_for(&cfg.general.site_url, path);
    let seo_ctx = seo_context(&cfg, &page_title);
    let css_href = crate::css::active_href(&state.db.read_pool).await;

    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": page_title,
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": meta_description,
        "canonical": canonical,
        "og_type": "website",
        "og_title": page_title,
        "og_description": meta_description,
        "json_ld": String::new(),
        "robots_noindex": false,
        "css_active_href": css_href,
        "blog_total": total,
        "blog_cards": cards,
        "page": page,
        "total_pages": total_pages,
        "total": total,
        "has_prev": has_prev,
        "has_next": has_next,
        "prev_url": if has_prev { page_url(pag_base, page - 1) } else { String::new() },
        "next_url": if has_next { page_url(pag_base, page + 1) } else { String::new() },
        "page_numbers": pagination_items(page, total_pages, pag_base, None),
        // El real lleva body-class `blog`; aquí la clase va al <main> y
        // habilita el CSS de paginación (.post-type-archive-blog, aditivo en
        // podcast.css) sin tocar el archive de podcast.
        "main_class": "post-type-archive-blog",
        "comments": Vec::<Value>::new(),
        "comments_enabled": false,
        "comment_action": String::new(),
        "episodes": Vec::<Value>::new(),
        "seasons": Vec::<Value>::new(),
    });

    let env = state.templates.get();
    match render_template(&env, "blog.html", &ctx) {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(state, path, &e).await,
    }
}

/// Single-segment resolver: /{slug}/
/// Deterministic order: series -> page -> redirects -> 404.
/// Reserved slugs are never resolved here (specific routes handle them).
pub async fn series_or_page_detail(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
    Query(q): Query<PageQuery>,
) -> Response {
    let path = format!("/{slug}/");
    if is_reserved_slug(&slug) {
        return render_404(&state, &path).await;
    }

    // 1) Series (published wins)
    match crate::content::series_repo::get_by_slug(&state.db.read_pool, &slug).await {
        Ok(series) if series.status == crate::models::series::SeriesStatus::Published => {
            if is_podcast_series(&series) {
                // Paginación plana legacy retirada (D2): ?page=N → 301 a la
                // base (o ?season=N si la temporada viene y es válida).
                if q.page.is_some() {
                    let target = match resolve_podcast_season(
                        &state,
                        series.id,
                        q.season.as_deref(),
                    )
                    .await
                    {
                        Some(s) => format!("/{slug}/?season={s}"),
                        None => format!("/{slug}/"),
                    };
                    return permanent_redirect(target);
                }
                // ?season inexistente/no numérico → temporada por defecto.
                let season = resolve_podcast_season(&state, series.id, q.season.as_deref()).await;
                return render_series_landing(&state, &series, &path, 1, season).await;
            }
            return render_series_landing(&state, &series, &path, q.page.unwrap_or(1), None).await;
        }
        Ok(_) => { /* exists but not published -> fall through */ }
        Err(crate::error::AppError::NotFound(_)) => { /* continue */ }
        Err(e) => return error_response(&state, &path, &e).await,
    }

    // 2) Page (published)
    match crate::content::page_repo::get_by_slug(&state.db.read_pool, &slug).await {
        Ok(page) if page.status == crate::models::page::PageStatus::Published => {
            return render_static_page_detail(&state, &page, &path).await;
        }
        Ok(_) => { /* not published */ }
        Err(crate::error::AppError::NotFound(_)) => { /* continue */ }
        Err(e) => return error_response(&state, &path, &e).await,
    }

    // 3) Redirects table
    if let Some(resp) = try_redirect(&state, &path).await {
        return resp;
    }

    // 4) 404
    render_404(&state, &path).await
}

/// Ruta de tres segmentos `/{series_slug}/page/{n}/`: paginación estilo
/// WordPress (paridad de URLs con atareao.es). La página 1 se renderiza con
/// canonical de la base de la serie; fuera de rango se acota (como ?page=N).
/// Serie desconocida/no publicada → redirects → 404.
///
/// Podcast (paridad real, D1/D2): la paginación es INTRA-temporada
/// (`?season=N` obligatorio). Sin season o con season inexistente → 301 a la
/// base; página fuera de rango → 301 a `?season={n}`.
pub async fn series_page_detail(
    State(state): State<Arc<AppState>>,
    Path((slug, page_str)): Path<(String, String)>,
    Query(q): Query<PageQuery>,
) -> Response {
    let path = format!("/{slug}/page/{page_str}/");
    let Ok(page) = page_str.parse::<i64>() else {
        return render_404(&state, &path).await;
    };
    if page < 1 || is_reserved_slug(&slug) {
        return render_404(&state, &path).await;
    }
    match crate::content::series_repo::get_by_slug(&state.db.read_pool, &slug).await {
        Ok(series) if series.status == crate::models::series::SeriesStatus::Published => {
            if is_podcast_series(&series) {
                let Some(season) =
                    resolve_podcast_season(&state, series.id, q.season.as_deref()).await
                else {
                    return permanent_redirect(format!("/{slug}/"));
                };
                let seasons =
                    crate::content::episode_repo::season_counts(&state.db.read_pool, series.id)
                        .await
                        .unwrap_or_default();
                let count = seasons
                    .iter()
                    .find(|(s, _)| *s == season)
                    .map(|(_, c)| *c)
                    .unwrap_or(0);
                let total_pages = ((count + 49) / 50).max(1);
                if page > total_pages {
                    return permanent_redirect(format!("/{slug}/?season={season}"));
                }
                // Página 1: canonical = base (evita duplicar /page/1/).
                let canonical_path = if page <= 1 {
                    format!("/{slug}/")
                } else {
                    path.clone()
                };
                return render_series_landing(&state, &series, &canonical_path, page, Some(season))
                    .await;
            }
            // Página 1: canonical = base de la serie (evita duplicar /page/1/).
            let canonical_path = if page <= 1 {
                format!("/{slug}/")
            } else {
                path.clone()
            };
            return render_series_landing(&state, &series, &canonical_path, page, None).await;
        }
        Ok(_) => { /* existe pero no publicada -> fall through */ }
        Err(crate::error::AppError::NotFound(_)) => { /* continue */ }
        Err(e) => return error_response(&state, &path, &e).await,
    }
    if let Some(resp) = try_redirect(&state, &path).await {
        return resp;
    }
    render_404(&state, &path).await
}

async fn try_redirect(state: &Arc<AppState>, path: &str) -> Option<Response> {
    if let Some(row) = super::redirects::lookup_redirect(&state.db.read_pool, path).await {
        if super::redirects::is_safe_redirect_target(&row.to_path)
            && !super::redirects::is_self_loop(path, &row.to_path)
        {
            let status = super::redirects::status_from_code(row.status_code);
            return Some(
                Response::builder()
                    .status(status)
                    .header(header::LOCATION, row.to_path)
                    .body(axum::body::Body::empty())
                    .unwrap_or_else(|_| status.into_response()),
            );
        }
    }
    None
}

/// Two-segment episode resolver: /{series_slug}/{identifier}/
/// Identifier resolves to the same episode by number OR by slug.
/// Deterministic precedence when identifier is numeric: NUMBER FIRST, then slug.
pub(crate) async fn episode_detail_public(
    State(state): State<Arc<AppState>>,
    MaybeConnectInfo(connect_addr): MaybeConnectInfo,
    headers: HeaderMap,
    Path((series_slug, identifier)): Path<(String, String)>,
) -> Response {
    let path = format!("/{series_slug}/{identifier}/");
    if is_reserved_slug(&series_slug) {
        if let Some(resp) = try_redirect(&state, &path).await {
            return resp;
        }
        return render_404(&state, &path).await;
    }

    let series =
        match crate::content::series_repo::get_by_slug(&state.db.read_pool, &series_slug).await {
            Ok(s) if s.status == crate::models::series::SeriesStatus::Published => s,
            Ok(_) | Err(crate::error::AppError::NotFound(_)) => {
                if let Some(resp) = try_redirect(&state, &path).await {
                    return resp;
                }
                return render_404(&state, &path).await;
            }
            Err(e) => return error_response(&state, &path, &e).await,
        };

    let episode = match resolve_episode(&state, series.id, &identifier).await {
        Ok(Some(ep)) if ep.status == crate::models::episode::EpisodeStatus::Published => ep,
        Ok(_) => {
            if let Some(resp) = try_redirect(&state, &path).await {
                return resp;
            }
            return render_404(&state, &path).await;
        }
        Err(e) => return error_response(&state, &path, &e).await,
    };

    // Contador de views (paridad atareao-views): dedup por IP/día UTC.
    // Best-effort — un fallo aquí no impide mostrar el detalle.
    let ip = client_ip(&headers, connect_addr, state.config.trust_proxy);
    let site_url = state.settings.get().general.site_url.clone();
    let ip_hash = hash_ip(&ip, &site_url);
    let day = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let views = match crate::content::episode_repo::record_view(
        &state.db.write_pool,
        episode.id,
        &ip_hash,
        &day,
    )
    .await
    {
        Ok(v) => v,
        Err(e) => {
            warn!(error = %e, episode_id = episode.id, "no se pudo registrar la view");
            0
        }
    };

    render_episode_detail(&state, &series, &episode, &path, views).await
}

async fn resolve_episode(
    state: &Arc<AppState>,
    series_id: i64,
    identifier: &str,
) -> crate::error::AppResult<Option<crate::models::episode::Episode>> {
    // Deterministic precedence: numeric -> number first, then slug.
    if let Ok(num) = identifier.parse::<i32>() {
        match crate::content::episode_repo::get_by_number(&state.db.read_pool, series_id, num).await
        {
            Ok(ep) => return Ok(Some(ep)),
            Err(crate::error::AppError::NotFound(_)) => { /* fall through to slug */ }
            Err(e) => return Err(e),
        }
        match crate::content::episode_repo::get_by_slug(&state.db.read_pool, series_id, identifier)
            .await
        {
            Ok(ep) => return Ok(Some(ep)),
            Err(crate::error::AppError::NotFound(_)) => return Ok(None),
            Err(e) => return Err(e),
        }
    }

    match crate::content::episode_repo::get_by_slug(&state.db.read_pool, series_id, identifier)
        .await
    {
        Ok(ep) => Ok(Some(ep)),
        Err(crate::error::AppError::NotFound(_)) => Ok(None),
        Err(e) => Err(e),
    }
}

async fn render_series_landing(
    state: &Arc<AppState>,
    series: &crate::models::series::Series,
    path: &str,
    page: i64,
    season_q: Option<i16>,
) -> Response {
    let cfg = state.settings.get();
    let page = page.max(1);

    // Podcast: paridad con el real de atareao.es (temporadas, 50/página,
    // tarjetas reales con player inline) — rama propia.
    if is_podcast_series(series) {
        return render_podcast_landing(state, series, &cfg, path, page, season_q).await;
    }

    // Resto de series: card archive (paridad /aplicaciones/ real) — 6 por página,
    // plano (sin agrupar por temporada).
    let per_page: i64 = 6;

    let episodes = match crate::content::episode_repo::list_by_series(
        &state.db.read_pool,
        series.id,
        crate::content::episode_repo::EpisodeListFilter {
            status: Some(crate::models::episode::EpisodeStatus::Published),
            ..Default::default()
        },
    )
    .await
    {
        Ok((v, _total)) => v,
        Err(e) => return error_response(state, path, &e).await,
    };

    let total = episodes.len() as i64;
    let total_pages = if total == 0 {
        1
    } else {
        ((total + per_page - 1) / per_page).max(1)
    };
    let page = page.min(total_pages);
    let offset = ((page - 1) * per_page) as usize;
    let page_items: Vec<_> = episodes
        .into_iter()
        .skip(offset)
        .take(per_page as usize)
        .collect();

    // Group by season, preserving encounter order.
    let mut seasons: Vec<Value> = Vec::new();
    let mut current_season: Option<i16> = None;
    let mut current_eps: Vec<Value> = Vec::new();
    let series_type = series.r#type.to_string();
    for ep in &page_items {
        if current_season != Some(ep.season) {
            if let Some(season_num) = current_season.take() {
                seasons.push(json!({"number": season_num, "episodes": current_eps}));
                current_eps = Vec::new();
            }
            current_season = Some(ep.season);
        }
        current_eps.push(episode_card(&series.slug, ep));
    }
    if let Some(season_num) = current_season {
        seasons.push(json!({"number": season_num, "episodes": current_eps}));
    }

    let flat_episodes: Vec<Value> = page_items
        .iter()
        .map(|ep| episode_card(&series.slug, ep))
        .collect();

    // Cards del archive (markup real podcast-archive-layout, thumb 120), como
    // /blog/ y el /aplicaciones/ real. blog_card toma EpisodeWithSeries.
    let cards: Vec<Value> = page_items
        .iter()
        .map(|ep| {
            let ews = crate::content::episode_repo::EpisodeWithSeries {
                episode: ep.clone(),
                series_title: series.title.clone(),
                series_slug: series.slug.clone(),
                r#type: series_type.clone(),
            };
            blog_card(&ews, &state.config.media_dir)
        })
        .collect();

    let page_title = series
        .seo_title
        .clone()
        .unwrap_or_else(|| series.title.clone());
    let meta_description = series
        .seo_description
        .clone()
        .or_else(|| series.description.clone())
        .unwrap_or_else(|| cfg.general.site_description.clone());
    let canonical = seo::canonical_for(&cfg.general.site_url, path);
    let seo_ctx = seo_context(&cfg, &page_title);
    let css_href = crate::css::active_href(&state.db.read_pool).await;
    let has_prev = page > 1;
    let has_next = page < total_pages;
    // Base de paginación: en la ruta /{slug}/page/{n}/ el canonical es la
    // propia página, pero los enlaces de paginación apuntan a la base /{slug}/.
    let pag_base: &str = match path.rfind("page/") {
        Some(i) => &path[..i],
        None => path,
    };
    // Manual JSON-LD is admin-controlled: only accept parseable JSON and sanitize
    // for safe embedding in a <script> block (prevents stored XSS via </script> breakout).
    let series_json_ld = series
        .seo_json_ld
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| {
            serde_json::from_str::<serde_json::Value>(s).ok()?;
            Some(crate::json_ld::sanitize_json_ld(s))
        })
        .unwrap_or_default();

    // Comentarios de la intro de serie (episode_id virtual 0) solo si la serie lo permite.
    // T5.7-bis pendiente: el endpoint POST público actual resuelve por /{series}/{identifier}/comments/
    // (dos segmentos) y no soporta intro virtual. Se muestra hilo (solo lectura) y se omite formulario.
    let (series_comments, series_comments_enabled, series_comment_action) =
        if series.allow_comments_on_intro {
            let comments = match comment_repo::get_thread(&state.db.read_pool, 0).await {
                Ok(threads) => threads
                    .iter()
                    .filter_map(comment_thread_to_ctx)
                    .collect::<Vec<_>>(),
                Err(e) => {
                    warn!(error = %e, "no se pudo cargar hilo de comentarios intro");
                    Vec::new()
                }
            };
            (comments, true, String::new())
        } else {
            (Vec::new(), false, String::new())
        };

    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": page_title,
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": meta_description,
        "canonical": canonical,
        "og_type": "website",
        "og_title": series.title,
        "og_description": series.description.clone().unwrap_or_default(),
        "json_ld": series_json_ld,
        "robots_noindex": false,
        "css_active_href": css_href,
        "series": {
            "title": series.title,
            "slug": series.slug,
            "type": series_type,
            "description": series.description,
            "description_html": series.description_html,
            "intro_content_md": series.intro_content_md,
            "intro_content_html": series.intro_content_html,
            "cover_image": series.cover_image,
        },
        "episodes": flat_episodes,
        "seasons": seasons,
        "cards": cards,
        "page": page,
        "total_pages": total_pages,
        "total": total,
        "has_prev": has_prev,
        "has_next": has_next,
        "prev_url": if has_prev { page_url(pag_base, page - 1) } else { String::new() },
        "next_url": if has_next { page_url(pag_base, page + 1) } else { String::new() },
        "page_numbers": pagination_items(page, total_pages, pag_base, None),
        // Clase archive para que el CSS de paginación scopeado (podcast.css)
        // aplique también a las series no-podcast (paridad con blog/search).
        "main_class": "post-type-archive-series",
        "comments": series_comments,
        "comments_enabled": series_comments_enabled,
        "comment_action": series_comment_action,
    });

    // Landing de serie (#116): usa series.template con fallback a series.html.
    let env = state.templates.get();
    let requested = if series.template.trim().is_empty() {
        "series.html"
    } else {
        series.template.as_str()
    };
    let result = render_template(&env, requested, &ctx);
    let result = if result.is_err() && requested != "series.html" {
        warn!(
            template = requested,
            series_id = series.id,
            "plantilla de landing no disponible; fallback a series.html"
        );
        render_template(&env, "series.html", &ctx)
    } else {
        result
    };
    match result {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(state, path, &e).await,
    }
}

/// Landing de podcast (paridad con el real de atareao.es, PLAN-048 D1/D2/D7):
/// temporada más reciente por defecto (o `?season=N`), 50 por página, número
/// DESC, canonical de la base (propio en `/page/N/`), nav de temporadas real
/// (dropdown + prev/next + recuento) y tarjetas con player inline.
async fn render_podcast_landing(
    state: &Arc<AppState>,
    series: &crate::models::series::Series,
    cfg: &RuntimeConfig,
    path: &str,
    page: i64,
    season_q: Option<i16>,
) -> Response {
    let per_page: i64 = 50;
    let seasons =
        match crate::content::episode_repo::season_counts(&state.db.read_pool, series.id).await {
            Ok(v) => v,
            Err(e) => return error_response(state, path, &e).await,
        };
    // Temporada más reciente por defecto. `season_q` llega ya validada desde
    // las rutas (resolve_podcast_season); None solo si no hubo query.
    let latest = seasons.first().map(|(s, _)| *s).unwrap_or(1);
    let season = season_q.unwrap_or(latest);
    let count = seasons
        .iter()
        .find(|(s, _)| *s == season)
        .map(|(_, c)| *c)
        .unwrap_or(0);
    let total_pages = ((count + per_page - 1) / per_page).max(1);
    let page = page.min(total_pages);

    let (items, _total) = match crate::content::episode_repo::list_by_series(
        &state.db.read_pool,
        series.id,
        crate::content::episode_repo::EpisodeListFilter {
            status: Some(crate::models::episode::EpisodeStatus::Published),
            season: Some(season),
            // Paridad real: dentro de temporada, número DESC.
            sort: Some("number".to_string()),
            order: Some("desc".to_string()),
            limit: Some(per_page),
            offset: Some(((page - 1) * per_page) as i64),
            ..Default::default()
        },
    )
    .await
    {
        Ok(v) => v,
        Err(e) => return error_response(state, path, &e).await,
    };

    let cards: Vec<Value> = items
        .iter()
        .map(|ep| podcast_card(&series.slug, ep, &state.config.media_dir))
        .collect();

    // Nav de temporadas: prev = temporada-1, next = temporada+1 (sólo si existe).
    let prev_season = if season > 1 && seasons.iter().any(|(s, _)| *s == season - 1) {
        Some(season - 1)
    } else {
        None
    };
    let next_season = if seasons.iter().any(|(s, _)| *s == season + 1) {
        Some(season + 1)
    } else {
        None
    };

    let pag_base = format!("/{}/", series.slug);
    let has_prev = page > 1;
    let has_next = page < total_pages;

    // Cabecera real: h1 «Podcasts» + intro «… — Temporada {n}» (D1). Sin
    // descripción en la serie, la constante del theme real.
    let intro_base = series
        .description
        .as_deref()
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .unwrap_or("El podcast de Linux y Open Source");
    let intro = format!("{intro_base} — Temporada {season}");

    let page_title = if page > 1 {
        format!(
            "{} - Página {page}",
            series.seo_title.as_deref().unwrap_or(&series.title)
        )
    } else {
        series
            .seo_title
            .clone()
            .unwrap_or_else(|| series.title.clone())
    };
    let meta_description = series
        .seo_description
        .clone()
        .or_else(|| series.description.clone())
        .unwrap_or_else(|| cfg.general.site_description.clone());
    let canonical = seo::canonical_for(&cfg.general.site_url, path);
    let seo_ctx = seo_context(cfg, &page_title);
    let css_href = crate::css::active_href(&state.db.read_pool).await;

    // Manual JSON-LD is admin-controlled: only accept parseable JSON and sanitize
    // for safe embedding in a <script> block (prevents stored XSS via </script> breakout).
    let series_json_ld = series
        .seo_json_ld
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| {
            serde_json::from_str::<serde_json::Value>(s).ok()?;
            Some(crate::json_ld::sanitize_json_ld(s))
        })
        .unwrap_or_default();

    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": page_title,
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": meta_description,
        "canonical": canonical,
        "og_type": "website",
        "og_title": series.title,
        "og_description": series.description.clone().unwrap_or_default(),
        "json_ld": series_json_ld,
        "robots_noindex": false,
        "css_active_href": css_href,
        "series": {
            "title": series.title,
            "slug": series.slug,
            "type": series.r#type.to_string(),
            "description": series.description,
            "description_html": series.description_html,
            "intro_content_md": series.intro_content_md,
            "intro_content_html": series.intro_content_html,
            "cover_image": series.cover_image,
        },
        "intro": intro,
        "podcast_cards": cards,
        "season_nav": {
            "seasons": seasons
                .iter()
                .map(|(s, c)| json!({"number": s, "count": c}))
                .collect::<Vec<_>>(),
            "current": season,
            "count": count,
            "prev_season": prev_season,
            "next_season": next_season,
            "base": pag_base,
        },
        "page": page,
        "total_pages": total_pages,
        "total": count,
        "has_prev": has_prev,
        "has_next": has_next,
        "prev_url": if has_prev { page_url_season(&pag_base, page - 1, season) } else { String::new() },
        "next_url": if has_next { page_url_season(&pag_base, page + 1, season) } else { String::new() },
        "page_numbers": pagination_items(page, total_pages, &pag_base, Some(season)),
        // El site-main real mide 900px (site.css); el grid podcast va en 2
        // columnas. La clase replica el body-class real para que el CSS del
        // listado (prefijado .post-type-archive-podcast) gane al cascade.
        "main_class": "post-type-archive-podcast",
        "comments": Vec::<Value>::new(),
        "comments_enabled": false,
        "comment_action": String::new(),
        "episodes": Vec::<Value>::new(),
        "seasons": Vec::<Value>::new(),
    });

    // Landing de serie (#116): usa series.template con fallback a series.html.
    let env = state.templates.get();
    let requested = if series.template.trim().is_empty() {
        "series.html"
    } else {
        series.template.as_str()
    };
    let result = render_template(&env, requested, &ctx);
    let result = if result.is_err() && requested != "series.html" {
        warn!(
            template = requested,
            series_id = series.id,
            "plantilla de landing no disponible; fallback a series.html"
        );
        render_template(&env, "series.html", &ctx)
    } else {
        result
    };
    match result {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(state, path, &e).await,
    }
}

pub(crate) struct MaybeConnectInfo(pub Option<SocketAddr>);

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
        if let Some(real) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
            let ip = real.trim();
            if !ip.is_empty() {
                return ip.to_string();
            }
        }
    }
    connect
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|| "0.0.0.0".to_string())
}

fn hash_ip(ip: &str, site_url: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("{ip}:{site_url}").as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Percent-encode (RFC 3986): conserva los unreserved `A-Za-z0-9-_.~` y
/// codifica el resto como `%XX` (UTF-8 byte a byte; espacio → `%20`). Para
/// construir URLs de compartir (X/Mastodon/Telegram); MiniJinja no tiene
/// filter de URL-encode.
fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn text_response(status: StatusCode, body: &str) -> Response {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(axum::body::Body::from(body.to_string()))
        .unwrap_or_else(|_| Response::new(axum::body::Body::empty()))
}

pub(crate) async fn create_comment_public(
    State(state): State<Arc<AppState>>,
    MaybeConnectInfo(connect_addr): MaybeConnectInfo,
    Path((series_slug, identifier)): Path<(String, String)>,
    headers: HeaderMap,
    Form(form): Form<CommentForm>,
) -> Response {
    let path = format!("/{series_slug}/{identifier}/");
    if is_reserved_slug(&series_slug) {
        return render_404(&state, &path).await;
    }

    let series =
        match crate::content::series_repo::get_by_slug(&state.db.read_pool, &series_slug).await {
            Ok(s) if s.status == crate::models::series::SeriesStatus::Published => s,
            Ok(_) | Err(crate::error::AppError::NotFound(_)) => {
                return render_404(&state, &path).await;
            }
            Err(e) => return error_response(&state, &path, &e).await,
        };

    let episode = match resolve_episode(&state, series.id, &identifier).await {
        Ok(Some(ep)) if ep.status == EpisodeStatus::Published => ep,
        Ok(_) => return render_404(&state, &path).await,
        Err(e) => return error_response(&state, &path, &e).await,
    };

    if form
        .website
        .as_deref()
        .is_some_and(|w| !w.trim().is_empty())
    {
        // Honeypot relleno → bot. No se persiste, pero se responde con el
        // mismo flujo de éxito que un comentario válido para no revelar
        // el mecanismo (spec Fase 3).
        return comment_post_success(&series_slug, &identifier);
    }

    if form.author_name.trim().is_empty() || form.content_md.trim().is_empty() {
        return text_response(
            StatusCode::UNPROCESSABLE_ENTITY,
            "author_name y content_md son obligatorios",
        );
    }

    let settings = state.settings.get();
    let site_url = settings.general.site_url.clone();
    let trust_proxy = state.config.trust_proxy;
    let ip = client_ip(&headers, connect_addr, trust_proxy);
    let ip_hash = hash_ip(&ip, &site_url);

    let since = (chrono::Utc::now() - chrono::Duration::hours(1))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    match comment_repo::count_recent_by_ip(&state.db.read_pool, &ip_hash, &since).await {
        Ok(count) if count >= 10 => {
            return text_response(StatusCode::TOO_MANY_REQUESTS, "demasiados comentarios");
        }
        Ok(_) => {}
        Err(e) => return error_response(&state, &path, &e).await,
    }

    let rendered = render_markdown(&form.content_md);
    let user_agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let new_comment = NewComment {
        episode_id: episode.id,
        parent_id: form.parent_id,
        author_name: form.author_name.trim().to_string(),
        author_email: form.author_email.filter(|s| !s.trim().is_empty()),
        author_url: form.author_url.filter(|s| !s.trim().is_empty()),
        content_md: form.content_md,
        content_html: rendered.html,
        status: CommentStatus::Pending,
        mastodon_url: None,
        mastodon_account: None,
        ip_hash: Some(ip_hash),
        user_agent,
    };

    let created = match comment_repo::create(&state.db.write_pool, &new_comment).await {
        Ok(c) => c,
        Err(e) => return error_response(&state, &path, &e).await,
    };

    state.events.publish(Event::CommentCreated {
        comment_id: created.id,
        episode_id: created.episode_id,
        author_name: created.author_name.clone(),
        status: created.status,
    });

    comment_post_success(&series_slug, &identifier)
}

/// 303 → `/{serie}/{ep}/#comments`: el flujo de éxito de un comentario.
/// También se usa para rechazar en silencio el honeypot (no revelar el
/// mecanismo al bot).
fn comment_post_success(series_slug: &str, identifier: &str) -> Response {
    let location = format!("/{series_slug}/{identifier}/#comments");
    Response::builder()
        .status(StatusCode::SEE_OTHER)
        .header(header::LOCATION, location)
        .body(axum::body::Body::empty())
        .unwrap_or_else(|_| Response::new(axum::body::Body::empty()))
}

fn comment_thread_to_ctx(thread: &crate::models::comment::CommentThread) -> Option<Value> {
    if thread.comment.status != CommentStatus::Approved {
        return None;
    }
    let children: Vec<Value> = thread
        .children
        .iter()
        .filter_map(comment_thread_to_ctx)
        .collect();
    // Fecha de comentario como el real: «sábado, 03 de octubre de 2026 a
    // las 12:46». Los comentarios se guardan en UTC (el CMS no tiene
    // infraestructura de timezone; desviación documentada).
    let created_at = format_comment_datetime(thread.comment.created_at);
    let created_at_iso = thread
        .comment
        .created_at
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    let is_federated =
        thread.comment.mastodon_url.is_some() || thread.comment.mastodon_account.is_some();
    let initial = thread
        .comment
        .author_name
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    Some(json!({
        "id": thread.comment.id,
        "author_name": thread.comment.author_name,
        "author_url": thread.comment.author_url,
        "content_html": thread.comment.content_html,
        "created_at": created_at,
        "created_at_iso": created_at_iso,
        "children": children,
        "is_federated": is_federated,
        "initial": initial,
    }))
}

/// Fecha de comentario con día de semana, día con cero y hora 24 h, como el
/// real: «sábado, 03 de octubre de 2026 a las 12:46».
fn format_comment_datetime(dt: chrono::DateTime<chrono::Utc>) -> String {
    format!("{} a las {}", weekday_date(dt, true), dt.format("%H:%M"))
}

/// Total de comentarios del árbol de hilos (ya filtrado a aprobados por
/// `comment_thread_to_ctx`). Se usa para el count del meta del detalle.
fn count_comments_ctx(list: &[Value]) -> i64 {
    list.iter()
        .map(|c| {
            1 + c
                .get("children")
                .and_then(Value::as_array)
                .map(|ch| count_comments_ctx(ch))
                .unwrap_or(0)
        })
        .sum()
}

async fn render_episode_detail(
    state: &Arc<AppState>,
    series: &crate::models::series::Series,
    episode: &crate::models::episode::Episode,
    path: &str,
    views: i64,
) -> Response {
    let cfg = state.settings.get();
    let page_title = episode
        .seo_title
        .clone()
        .unwrap_or_else(|| episode.title.clone());
    let meta_description = episode
        .seo_description
        .clone()
        .or_else(|| episode.excerpt.clone())
        .unwrap_or_else(|| cfg.general.site_description.clone());
    let canonical = seo::canonical_for(&cfg.general.site_url, path);
    // URLs de compartir (paridad atareao.es: X, Mastodon, Telegram). Title y
    // URL canonical van percent-encoded (%20, no +) construidos aquí porque
    // MiniJinja no tiene filter de URL-encode.
    let enc_title = percent_encode(&episode.title);
    let enc_url = percent_encode(&canonical);
    let share_x = format!("https://twitter.com/intent/tweet?text={enc_title}&url={enc_url}");
    let share_mastodon = format!("https://mastodon.social/share?text={enc_title}%20{enc_url}");
    let share_telegram = format!("https://t.me/share/url?url={enc_url}&text={enc_title}");
    let seo_ctx = seo_context(&cfg, &page_title);
    let css_href = crate::css::active_href(&state.db.read_pool).await;
    // Manual JSON-LD is admin-controlled: only accept parseable JSON and sanitize
    // for safe embedding in a <script> block (prevents stored XSS via </script> breakout).
    // Falls back to the auto generator when absent or invalid.
    let json_ld = episode
        .seo_json_ld
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| {
            serde_json::from_str::<serde_json::Value>(s).ok()?;
            Some(crate::json_ld::sanitize_json_ld(s))
        })
        .unwrap_or_else(|| crate::json_ld::generate_json_ld(series, episode));

    let comments = match comment_repo::get_thread(&state.db.read_pool, episode.id).await {
        Ok(threads) => threads
            .iter()
            .filter_map(comment_thread_to_ctx)
            .collect::<Vec<_>>(),
        Err(e) => {
            warn!(error = %e, episode_id = episode.id, "no se pudo cargar hilo de comentarios");
            Vec::new()
        }
    };
    let comment_action = format!(
        "/{}/{}/comments/",
        series.slug,
        if episode.slug.is_empty() {
            episode.number.to_string()
        } else {
            episode.slug.clone()
        }
    );

    // Navegación anterior/siguiente (paridad atareao.es, Fase 3): sólo
    // publicados y por NÚMERO (season→number, sin-envolver). El sitio real
    // navega por número, no por fecha (en producción pueden cruzarse).
    let (prev_neighbor, next_neighbor) = match crate::content::episode_repo::get_neighbors_public(
        &state.db.read_pool,
        series.id,
        episode.season,
        episode.number,
        episode.id,
    )
    .await
    {
        Ok(pair) => pair,
        Err(e) => return error_response(state, path, &e).await,
    };
    let neighbor_json = |n: &crate::content::episode_repo::EpisodeNeighborPublic| {
        json!({
            "title": n.title,
            "url": crate::public::urls::episode_public_url(&series.slug, &n.slug, n.number),
            "number": n.number,
            "excerpt": n.excerpt,
        })
    };
    let prev_episode = prev_neighbor.as_ref().map(neighbor_json);
    let next_episode = next_neighbor.as_ref().map(neighbor_json);
    let comment_count = count_comments_ctx(&comments);

    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": page_title,
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": meta_description,
        "canonical": canonical,
        "og_type": "article",
        "og_title": episode.title,
        "og_description": episode.excerpt.clone().unwrap_or_default(),
        "og_image": episode.featured_image_url.as_deref().map(|u| {
            // og:image exige URL absoluta; la destacada se guarda relativa legacy.
            if u.starts_with('/') {
                format!("{}{u}", cfg.general.site_url.trim_end_matches('/'))
            } else {
                u.to_string()
            }
        }),
        "json_ld": json_ld,
        "robots_noindex": false,
        "css_active_href": css_href,
        "series": {
            "title": series.title,
            "slug": series.slug,
            "type": series.r#type.to_string(),
        },
        "episode": {
            "id": episode.id,
            "title": episode.title,
            "slug": episode.slug,
            "number": episode.number,
            "season": episode.season,
            "summary": episode.excerpt,
            "content_html": episode.content_html,
            "published_at": episode.published_at,
            "published_at_display": format_date_display(episode.published_at),
            // Meta del detalle real: día de semana con día con cero.
            "published_at_meta": format_date_weekday_padded(episode.published_at),
            "duration_display": format_duration_display(
                episode.meta.audio.as_ref().and_then(|a| a.duration),
            ),
            // Audio del meta para el player custom (vacío → sin player).
            "audio_url": episode
                .meta
                .audio
                .as_ref()
                .map(|a| a.url.trim())
                .filter(|u| !u.is_empty()),
            // Imagen destacada (import WXR / backfill); Null → sin figura.
            "image_url": episode.featured_image_url,
            "updated_at": episode.updated_at,
        },
        "post": {
            "title": episode.title,
            "slug": episode.slug,
            "post_type": series.r#type.to_string(),
            "summary": episode.excerpt,
            "content_html": episode.content_html,
            "published_at": episode.published_at,
            "updated_at": episode.updated_at,
        },
        "comments": comments,
        "comments_enabled": true,
        "comment_action": comment_action,
        "comment_count": comment_count,
        // Autor fijo del sitio real (monousuario): texto plano, sin link.
        "author": "atareao",
        // Contador de views (paridad atareao-views), dedup por IP/día.
        "views": views,
        // URLs de compartir pre-encode (X / Mastodon / Telegram).
        "share_x": share_x,
        "share_mastodon": share_mastodon,
        "share_telegram": share_telegram,
        "prev_episode": prev_episode,
        "next_episode": next_episode,
        // Ancho 900 px del detalle real (podcast.css); sin clase de body.
        "main_class": "",
    });

    // Cascada de plantilla (#116): episode.template → series.episode_template
    // → default por tipo de serie. Episodio sin serie → `episode.html`.
    // Fallback si la pedida no existe/falla: default del tipo → `episode.html`.
    let env = state.templates.get();
    let result = if episode.series_id.is_none() {
        // Sin serie no se evalúa la cascada por tipo.
        render_template(&env, "episode.html", &ctx)
    } else {
        let type_default = match series.r#type {
            crate::models::series::SeriesType::Post => "post.html",
            crate::models::series::SeriesType::Podcast => "podcast.html",
            crate::models::series::SeriesType::Show => "show.html",
        };
        let requested: &str = episode
            .template
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .or_else(|| {
                series
                    .episode_template
                    .as_deref()
                    .map(str::trim)
                    .filter(|t| !t.is_empty())
            })
            .unwrap_or(type_default);

        let result = render_template(&env, requested, &ctx);
        // Fallback 1: default del tipo; fallback 2: episode.html.
        let result = if result.is_err() && requested != type_default {
            warn!(
                template = requested,
                episode_id = episode.id,
                "plantilla de episodio no disponible; fallback al default del tipo"
            );
            render_template(&env, type_default, &ctx)
        } else {
            result
        };
        let result = if result.is_err() && requested != "episode.html" {
            warn!(
                template = requested,
                episode_id = episode.id,
                "default del tipo no disponible; fallback final a episode.html"
            );
            render_template(&env, "episode.html", &ctx)
        } else {
            result
        };
        result
    };
    match result {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(state, path, &e).await,
    }
}

async fn render_static_page_detail(
    state: &Arc<AppState>,
    page: &crate::models::page::Page,
    path: &str,
) -> Response {
    let cfg = state.settings.get();
    let page_title = page.seo_title.clone().unwrap_or_else(|| page.title.clone());
    let meta_description = page
        .seo_description
        .clone()
        .unwrap_or_else(|| cfg.general.site_description.clone());
    let canonical = seo::canonical_for(&cfg.general.site_url, path);
    let seo_ctx = seo_context(&cfg, &page_title);
    let css_href = crate::css::active_href(&state.db.read_pool).await;
    // Manual JSON-LD is admin-controlled: only accept parseable JSON and sanitize
    // for safe embedding in a <script> block (prevents stored XSS via </script> breakout).
    let page_json_ld = page
        .seo_json_ld
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .and_then(|s| {
            serde_json::from_str::<serde_json::Value>(s).ok()?;
            Some(crate::json_ld::sanitize_json_ld(s))
        })
        .unwrap_or_default();

    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": page_title,
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": meta_description,
        "canonical": canonical,
        "og_type": "website",
        "og_title": page.title,
        "og_description": meta_description,
        "json_ld": page_json_ld,
        "robots_noindex": false,
        "css_active_href": css_href,
        "page": {
            "title": page.title,
            "slug": page.slug,
            "content_html": page.content_html,
        },
        "post": {
            "title": page.title,
            "slug": page.slug,
            "post_type": "page",
            "summary": Value::Null,
            "content_html": page.content_html,
            "published_at": Value::Null,
            "updated_at": page.updated_at,
        },
    });

    // Usar la plantilla personalizada de la página si está definida, sino
    // `page.html`, con fallback al embebido si no está disponible (ej. borrada de BD).
    let requested = if page.template.trim().is_empty() {
        "page.html"
    } else {
        page.template.as_str()
    };
    let env = state.templates.get();
    let result = render_template(&env, requested, &ctx);
    let result = if result.is_err() && requested != "page.html" {
        render_template(&env, "page.html", &ctx)
    } else {
        result
    };
    match result {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(state, path, &e).await,
    }
}
// ── Estáticos ───────────────────────────────────────────────────────────────

pub async fn serve_static(headers: HeaderMap, Path(path): Path<String>) -> Response {
    match PublicAssets::get(&path) {
        Some(content) => {
            let ct = mime_guess::from_path(&path)
                .first_or_text_plain()
                .to_string();
            // ETag determinista sobre el contenido embebido (rust-embed no
            // expone mtime). Cache-Control: no-cache fuerza a revalidar con
            // If-None-Match; tras un deploy el contenido cambia → ETag nuevo →
            // 200 con el asset fresco (sin hard refresh). Issue #166.
            let etag = format!("\"{}\"", crate::media::sha256_hex(&content.data));
            if let Some(inm) = headers
                .get(header::IF_NONE_MATCH)
                .and_then(|v| v.to_str().ok())
            {
                if inm.trim() == etag {
                    return Response::builder()
                        .status(StatusCode::NOT_MODIFIED)
                        .header(header::ETAG, &etag)
                        .header(header::CACHE_CONTROL, "no-cache")
                        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
                        .body(axum::body::Body::empty())
                        .unwrap();
                }
            }
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, ct)
                .header(header::CACHE_CONTROL, "no-cache")
                .header(header::ETAG, &etag)
                .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
                .body(axum::body::Body::from(content.data.to_vec()))
                .unwrap_or_else(|_| Response::new(axum::body::Body::empty()))
        }
        None => (StatusCode::NOT_FOUND, "No encontrado").into_response(),
    }
}

// ── Media subida (disco) ────────────────────────────────────────────────────
// Hand-rolled (no ServeDir): necesitamos control exacto de traversal, 404,
// Content-Type por extensión y cabeceras de caché/ETag/304.
pub async fn serve_media(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Path(path): Path<String>,
) -> Response {
    serve_media_rel(&state, headers, &path).await
}

/// Sirve `<media_dir>/_data/<path>` preservando las URLs legacy de WordPress
/// (`/wp-content/uploads/...`): el contenido migrado (1110+ episodios) las
/// referencia en absoluto y el requisito duro es no romperlas. El árbol
/// `_data/` es el layout del volumen de uploads compartido con wprs.
pub async fn serve_legacy_uploads(
    State(state): State<Arc<AppState>>,
    headers: axum::http::HeaderMap,
    Path(path): Path<String>,
) -> Response {
    serve_media_rel(&state, headers, &format!("_data/{path}")).await
}

async fn serve_media_rel(
    state: &Arc<AppState>,
    headers: axum::http::HeaderMap,
    rel: &str,
) -> Response {
    let Some(full) = crate::media::resolve_media_path(&state.config.media_dir, rel) else {
        return (StatusCode::NOT_FOUND, "No encontrado").into_response();
    };
    let meta = match tokio::fs::metadata(&full).await {
        Ok(m) if m.is_file() => m,
        _ => return (StatusCode::NOT_FOUND, "No encontrado").into_response(),
    };
    let ct = mime_guess::from_path(&full)
        .first_or_octet_stream()
        .to_string();
    let len = meta.len();
    let mtime = meta.modified().ok();
    let etag = {
        let secs = mtime
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        format!("\"{:x}-{:x}\"", len, secs)
    };
    if let Some(inm) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    {
        if inm.trim() == etag {
            return Response::builder()
                .status(StatusCode::NOT_MODIFIED)
                .header(header::ETAG, &etag)
                .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
                .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
                .header(header::CONTENT_DISPOSITION, "inline")
                .body(axum::body::Body::empty())
                .unwrap();
        }
    }
    if let Some(ims) = headers
        .get(header::IF_MODIFIED_SINCE)
        .and_then(|v| v.to_str().ok())
    {
        if let (Some(mtime), Ok(since)) = (mtime, httpdate::parse_http_date(ims)) {
            // Comparación a resolución de segundo (HTTP-date no tiene subsegundos).
            let msecs = mtime
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let ssecs = since
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            if msecs <= ssecs {
                return Response::builder()
                    .status(StatusCode::NOT_MODIFIED)
                    .header(header::ETAG, &etag)
                    .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
                    .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
                    .header(header::CONTENT_DISPOSITION, "inline")
                    .body(axum::body::Body::empty())
                    .unwrap();
            }
        }
    }
    // Streaming: no cargar el fichero entero en memoria.
    let file = match tokio::fs::File::open(&full).await {
        Ok(f) => f,
        Err(_) => return (StatusCode::NOT_FOUND, "No encontrado").into_response(),
    };
    let stream = tokio_util::io::ReaderStream::new(file);
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, ct)
        .header(header::CACHE_CONTROL, "public, max-age=31536000, immutable")
        .header(header::ETAG, &etag)
        .header(header::CONTENT_LENGTH, len.to_string())
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CONTENT_DISPOSITION, "inline");
    if let Some(mtime) = mtime {
        builder = builder.header(header::LAST_MODIFIED, httpdate::fmt_http_date(mtime));
    }
    builder
        .body(axum::body::Body::from_stream(stream))
        .unwrap_or_else(|_| Response::new(axum::body::Body::empty()))
}
