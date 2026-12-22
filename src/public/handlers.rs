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

use crate::config::settings::RuntimeConfig;
use crate::content::comment_repo::{self, NewComment};
use crate::content::models::Post;
use crate::events::comment::Event;
use crate::markdown::render_markdown;
use crate::models::comment::CommentStatus;
use crate::models::EpisodeStatus;
use crate::web::AppState;

use super::db;
use super::seo;

use super::templates::{render_template, PublicAssets};
use tracing::warn;

#[derive(Debug, Deserialize)]
pub struct PageQuery {
    pub page: Option<i64>,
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
}

pub fn register_public_routes(router: Router<Arc<AppState>>) -> Router<Arc<AppState>> {
    router
        .route("/", get(home))
        .route("/post/{slug}/", get(post_detail))
        .route("/page/{slug}/", get(page_detail)) // legacy: preserved
        .route("/note/{slug}/", get(note_detail))
        .route("/tutorial/{slug}/", get(tutorial_index))
        .route("/tutorial/{slug}/{chapter}/", get(chapter_detail))
        .route("/podcast/{slug}/", get(podcast_detail))
        .route("/software/{slug}/", get(software_detail))
        .route("/category/{slug}/", get(category_detail))
        .route("/tag/{slug}/", get(tag_detail))
        .route("/series/{slug}/", get(series_detail))
        .route("/search/", get(search_page))
        .route("/static/{*path}", get(serve_static))
        .route("/media/{*path}", get(serve_media))
        // ── New generic routes (registered LAST, lowest priority)
        // Must be AFTER all specific routes so they don't shadow them.
        // Single segment: series or page resolver (series → page → redirects → 404).
        .route("/{slug}/", get(series_or_page_detail))
        // Two segments: episode detail resolver (number-first, then slug).
        .route("/{series_slug}/{identifier}/", get(episode_detail_public))
        .route(
            "/{series_slug}/{identifier}/comments/",
            post(create_comment_public),
        )
}

fn per_page(state: &AppState) -> i64 {
    let n = state.settings.get().general.posts_per_page;
    if n == 0 {
        10
    } else {
        n as i64
    }
}

pub(crate) fn post_url(post: &Post, tutorial_slug: Option<&str>) -> String {
    match post.post_type.as_str() {
        "post" => format!("/post/{}/", post.slug),
        "page" => format!("/page/{}/", post.slug),
        "note" => format!("/note/{}/", post.slug),
        "podcast" => format!("/podcast/{}/", post.slug),
        "software" => format!("/software/{}/", post.slug),
        "tutorial" => format!("/tutorial/{}/", post.slug),
        "chapter" => {
            let tut = tutorial_slug.unwrap_or("");
            if tut.is_empty() {
                format!("/tutorial/{}/", post.slug)
            } else {
                format!("/tutorial/{}/{}/", tut, post.slug)
            }
        }
        _ => format!("/post/{}/", post.slug),
    }
}

fn post_card(post: &Post, tutorial_slug: Option<&str>) -> Value {
    json!({
        "title": post.title,
        "slug": post.slug,
        "post_type": post.post_type,
        "summary": post.summary,
        "url": post_url(post, tutorial_slug),
        "published_at": post.published_at,
        "updated_at": post.updated_at,
    })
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
    let limit = per_page(&state).min(10);

    let recent =
        match crate::content::episode_repo::list_recent_published(&state.db.read_pool, limit).await
        {
            Ok(v) => v,
            Err(e) => return error_response(&state, "/", &e).await,
        };

    let canonical = seo::canonical_for(&cfg.general.site_url, "/");
    let cards: Vec<Value> = recent
        .items
        .iter()
        .map(|h| {
            json!({
                "series_title": h.series_title,
                "title": h.episode.title,
                "published_at": h.episode.published_at,
                "excerpt": h.episode.excerpt,
                "url": crate::public::urls::episode_public_url(
                    &h.series_slug,
                    &h.episode.slug,
                    h.episode.number,
                ),
            })
        })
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
        "episodes": cards,
    });

    match render_template(&state.templates.get(), "home.html", &ctx) {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(&state, "/", &e).await,
    }
}

// ── Detalle genérico ────────────────────────────────────────────────────────

/// Resuelve la plantilla efectiva para `detail_response`:
/// `post.template_name` si existe en el entorno vigente; si no resuelve,
/// fallback a `default_template` con `warn!`. NULL/vacío = defecto.
fn resolve_effective_template<'a>(
    post_template_name: Option<&'a str>,
    default_template: &'a str,
    env: &minijinja::Environment<'static>,
) -> &'a str {
    match post_template_name {
        Some(name) if !name.trim().is_empty() => {
            if env.get_template(name).is_ok() {
                // `name` proviene del post (fuera del borrow de `default_template`
                // en la práctica); si no compila como &'static, caemos al defecto.
                // SAFETY de lifetimes: el caller pasa slices del post/default con
                // vida suficiente; esta firma los unifica en `'a`.
                name
            } else {
                warn!(
                    template_name = %name,
                    fallback = %default_template,
                    "template_name no resoluble en el entorno vigente; se usa la plantilla por defecto"
                );
                default_template
            }
        }
        _ => default_template,
    }
}

async fn detail_response(
    state: &Arc<AppState>,
    post_type: &str,
    slug: &str,
    template: &str,
    path: &str,
) -> Response {
    let post = match db::get_published_public_by_slug_and_type(&state.db.read_pool, slug, post_type)
        .await
    {
        Ok(Some(p)) => p,
        Ok(None) => return render_404(state, path).await,
        Err(e) => return error_response(state, path, &e).await,
    };
    let effective = resolve_effective_template(
        post.template_name.as_deref(),
        template,
        &state.templates.get(),
    );
    render_post_detail(state, &post, effective, path, None, None, None).await
}

async fn render_post_detail(
    state: &Arc<AppState>,
    post: &Post,
    template: &str,
    path: &str,
    podcast: Option<serde_json::Value>,
    podcast_row: Option<&db::PodcastEpisodeRow>,
    software: Option<serde_json::Value>,
) -> Response {
    let cfg = state.settings.get();

    // Obtener og_image desde og_image_id (prioridad) o featured_media_id
    let og_image_url = seo::fetch_og_image_url(
        &state.db.read_pool,
        &cfg.general.site_url,
        post.og_image_id.as_deref(),
        post.featured_media_id.as_deref(),
    )
    .await;

    // JSON-LD (usa og_image_url para la imagen)
    let canonical_for_jsonld = seo::canonical_for(&cfg.general.site_url, path);
    let json_ld = match post.post_type.as_str() {
        "podcast" => seo::json_ld_for_podcast(
            post,
            podcast_row,
            &cfg.general.site_url,
            &cfg.general.author_name,
            &canonical_for_jsonld,
        ),
        _ => seo::json_ld_for_post(
            post,
            &cfg.general.site_url,
            &cfg.general.author_name,
            &canonical_for_jsonld,
            og_image_url.as_deref(),
        ),
    };

    // Resolver SEO con precedencia override > derivado
    let site_config = seo::SiteSeoConfig {
        site_url: cfg.general.site_url.clone(),
        site_title: cfg.general.site_title.clone(),
        site_description: cfg.general.site_description.clone(),
    };
    let resolved = seo::resolve_seo(
        post,
        path,
        &site_config,
        None, // featured_media_url (ya incluido en og_image_url via fetch)
        og_image_url,
        json_ld,
    );
    let seo_ctx = seo_context(&cfg, &resolved.page_title);
    let css_href = crate::css::active_href(&state.db.read_pool).await;

    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": resolved.page_title,
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": resolved.meta_description,
        "canonical": resolved.canonical,
        "og_type": resolved.og_type,
        "og_title": resolved.og_title,
        "og_description": resolved.og_description,
        "og_image": resolved.og_image,
        "json_ld": resolved.json_ld,
        "robots_noindex": resolved.robots_noindex,
        "css_active_href": css_href,
        "post": {
            "title": post.title,
            "slug": post.slug,
            "post_type": post.post_type,
            "summary": post.summary,
            "content_html": post.content_html,
            "published_at": post.published_at,
            "updated_at": post.updated_at,
        },
        "podcast": podcast,
        "software": software,
    });

    match render_template(&state.templates.get(), template, &ctx) {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(state, path, &e).await,
    }
}

pub async fn post_detail(State(state): State<Arc<AppState>>, Path(slug): Path<String>) -> Response {
    let path = format!("/post/{slug}/");
    detail_response(&state, "post", &slug, "detail.html", &path).await
}

pub async fn page_detail(State(state): State<Arc<AppState>>, Path(slug): Path<String>) -> Response {
    let path = format!("/page/{slug}/");
    detail_response(&state, "page", &slug, "detail.html", &path).await
}

pub async fn note_detail(State(state): State<Arc<AppState>>, Path(slug): Path<String>) -> Response {
    let path = format!("/note/{slug}/");
    detail_response(&state, "note", &slug, "detail.html", &path).await
}

pub async fn podcast_detail(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> Response {
    let path = format!("/podcast/{slug}/");
    let post = match db::get_published_public_by_slug_and_type(
        &state.db.read_pool,
        &slug,
        "podcast",
    )
    .await
    {
        Ok(Some(p)) => p,
        Ok(None) => return render_404(&state, &path).await,
        Err(e) => return error_response(&state, &path, &e).await,
    };
    let episode = match db::get_podcast_episode(&state.db.read_pool, &post.id).await {
        Ok(v) => v,
        Err(e) => return error_response(&state, &path, &e).await,
    };
    let podcast_json = episode.as_ref().map(|e| {
        json!({
            "audio_url": e.audio_url,
            "audio_type": e.audio_type,
            "duration_seconds": e.duration_seconds,
            "episode_number": e.episode_number,
            "season_number": e.season_number,
            "episode_type": e.episode_type,
            "explicit": e.explicit,
        })
    });
    render_post_detail(
        &state,
        &post,
        "podcast.html",
        &path,
        podcast_json,
        episode.as_ref(),
        None,
    )
    .await
}

pub async fn software_detail(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> Response {
    let path = format!("/software/{slug}/");
    let post =
        match db::get_published_public_by_slug_and_type(&state.db.read_pool, &slug, "software")
            .await
        {
            Ok(Some(p)) => p,
            Ok(None) => return render_404(&state, &path).await,
            Err(e) => return error_response(&state, &path, &e).await,
        };
    let profile = match db::get_software_profile(&state.db.read_pool, &post.id).await {
        Ok(v) => v,
        Err(e) => return error_response(&state, &path, &e).await,
    };
    let cfg = state.settings.get();

    // Obtener og_image desde og_image_id (prioridad) o featured_media_id
    let og_image_url = seo::fetch_og_image_url(
        &state.db.read_pool,
        &cfg.general.site_url,
        post.og_image_id.as_deref(),
        post.featured_media_id.as_deref(),
    )
    .await;

    // JSON-LD específico de software
    let canonical_for_jsonld = seo::canonical_for(&cfg.general.site_url, &path);
    let json_ld = seo::json_ld_for_software(
        &post,
        profile.as_ref(),
        &cfg.general.site_url,
        &cfg.general.author_name,
        &canonical_for_jsonld,
    );

    // Resolver SEO con precedencia override > derivado
    let site_config = seo::SiteSeoConfig {
        site_url: cfg.general.site_url.clone(),
        site_title: cfg.general.site_title.clone(),
        site_description: cfg.general.site_description.clone(),
    };
    let resolved = seo::resolve_seo(&post, &path, &site_config, None, og_image_url, json_ld);
    let seo_ctx = seo_context(&cfg, &resolved.page_title);
    let css_href = crate::css::active_href(&state.db.read_pool).await;

    let software_json = profile.as_ref().map(|s| {
        json!({
            "version": s.version,
            "license": s.license,
            "repository_url": s.repository_url,
            "download_url": s.download_url,
            "platform": s.platform,
            "architecture": s.architecture,
        })
    });

    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": resolved.page_title,
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": resolved.meta_description,
        "canonical": resolved.canonical,
        "og_type": resolved.og_type,
        "og_title": resolved.og_title,
        "og_description": resolved.og_description,
        "og_image": resolved.og_image,
        "json_ld": resolved.json_ld,
        "robots_noindex": resolved.robots_noindex,
        "css_active_href": css_href,
        "post": {
            "title": post.title,
            "slug": post.slug,
            "post_type": post.post_type,
            "summary": post.summary,
            "content_html": post.content_html,
            "published_at": post.published_at,
            "updated_at": post.updated_at,
        },
        "software": software_json,
        "podcast": Value::Null,
    });
    match render_template(&state.templates.get(), "software.html", &ctx) {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(&state, &path, &e).await,
    }
}

// ── Tutorial ────────────────────────────────────────────────────────────────

pub async fn tutorial_index(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
) -> Response {
    let path = format!("/tutorial/{slug}/");
    let tutorial =
        match db::get_published_public_by_slug_and_type(&state.db.read_pool, &slug, "tutorial")
            .await
        {
            Ok(Some(p)) => p,
            Ok(None) => return render_404(&state, &path).await,
            Err(e) => return error_response(&state, &path, &e).await,
        };
    let chapters = match db::list_tutorial_chapters(&state.db.read_pool, &tutorial.id).await {
        Ok(v) => v,
        Err(e) => return error_response(&state, &path, &e).await,
    };
    let cfg = state.settings.get();

    // Obtener og_image desde og_image_id (prioridad) o featured_media_id
    let og_image_url = seo::fetch_og_image_url(
        &state.db.read_pool,
        &cfg.general.site_url,
        tutorial.og_image_id.as_deref(),
        tutorial.featured_media_id.as_deref(),
    )
    .await;

    // JSON-LD específico de tutorial
    let canonical_for_jsonld = seo::canonical_for(&cfg.general.site_url, &path);
    let json_ld = seo::json_ld_for_tutorial_index(
        &tutorial,
        &chapters,
        &cfg.general.site_url,
        &cfg.general.author_name,
        &canonical_for_jsonld,
    );

    // Resolver SEO con precedencia override > derivado
    let site_config = seo::SiteSeoConfig {
        site_url: cfg.general.site_url.clone(),
        site_title: cfg.general.site_title.clone(),
        site_description: cfg.general.site_description.clone(),
    };
    let resolved = seo::resolve_seo(&tutorial, &path, &site_config, None, og_image_url, json_ld);
    let seo_ctx = seo_context(&cfg, &resolved.page_title);
    let css_href = crate::css::active_href(&state.db.read_pool).await;

    let chapter_cards: Vec<Value> = chapters
        .iter()
        .map(|ch| post_card(ch, Some(&tutorial.slug)))
        .collect();
    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": resolved.page_title,
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": resolved.meta_description,
        "canonical": resolved.canonical,
        "og_type": resolved.og_type,
        "og_title": resolved.og_title,
        "og_description": resolved.og_description,
        "og_image": resolved.og_image,
        "json_ld": resolved.json_ld,
        "robots_noindex": resolved.robots_noindex,
        "css_active_href": css_href,
        "tutorial": {
            "title": tutorial.title,
            "slug": tutorial.slug,
            "summary": tutorial.summary,
            "content_html": tutorial.content_html,
        },
        "chapters": chapter_cards,
    });
    match render_template(&state.templates.get(), "tutorial.html", &ctx) {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(&state, &path, &e).await,
    }
}

pub async fn chapter_detail(
    State(state): State<Arc<AppState>>,
    Path((tutorial_slug, chapter_slug)): Path<(String, String)>,
) -> Response {
    let path = format!("/tutorial/{tutorial_slug}/{chapter_slug}/");
    let tutorial = match db::get_published_public_by_slug_and_type(
        &state.db.read_pool,
        &tutorial_slug,
        "tutorial",
    )
    .await
    {
        Ok(Some(p)) => p,
        Ok(None) => return render_404(&state, &path).await,
        Err(e) => return error_response(&state, &path, &e).await,
    };
    let chapters = match db::list_tutorial_chapters(&state.db.read_pool, &tutorial.id).await {
        Ok(v) => v,
        Err(e) => return error_response(&state, &path, &e).await,
    };
    let Some(chapter) = chapters.iter().find(|c| c.slug == chapter_slug) else {
        return render_404(&state, &path).await;
    };
    let cfg = state.settings.get();

    // Obtener og_image desde og_image_id (prioridad) o featured_media_id
    let og_image_url = seo::fetch_og_image_url(
        &state.db.read_pool,
        &cfg.general.site_url,
        chapter.og_image_id.as_deref(),
        chapter.featured_media_id.as_deref(),
    )
    .await;

    // JSON-LD específico de chapter
    let canonical_for_jsonld = seo::canonical_for(&cfg.general.site_url, &path);
    let json_ld = seo::json_ld_for_chapter(
        chapter,
        &tutorial,
        &cfg.general.site_url,
        &cfg.general.author_name,
        &canonical_for_jsonld,
    );

    // Resolver SEO con precedencia override > derivado
    let site_config = seo::SiteSeoConfig {
        site_url: cfg.general.site_url.clone(),
        site_title: cfg.general.site_title.clone(),
        site_description: cfg.general.site_description.clone(),
    };
    let resolved = seo::resolve_seo(chapter, &path, &site_config, None, og_image_url, json_ld);
    let seo_ctx = seo_context(&cfg, &resolved.page_title);
    let css_href = crate::css::active_href(&state.db.read_pool).await;

    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": resolved.page_title,
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": resolved.meta_description,
        "canonical": resolved.canonical,
        "og_type": resolved.og_type,
        "og_title": resolved.og_title,
        "og_description": resolved.og_description,
        "og_image": resolved.og_image,
        "json_ld": resolved.json_ld,
        "robots_noindex": resolved.robots_noindex,
        "css_active_href": css_href,
        "post": {
            "title": chapter.title,
            "slug": chapter.slug,
            "post_type": chapter.post_type,
            "summary": chapter.summary,
            "content_html": chapter.content_html,
            "published_at": chapter.published_at,
            "updated_at": chapter.updated_at,
            "chapter_order": chapter.chapter_order,
        },
        "tutorial": {"title": tutorial.title, "slug": tutorial.slug},
    });
    match render_template(&state.templates.get(), "chapter.html", &ctx) {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(&state, &path, &e).await,
    }
}

// ── Taxonomías ──────────────────────────────────────────────────────────────

async fn taxonomy_response(
    state: &Arc<AppState>,
    taxonomy: &str,
    slug: &str,
    page: i64,
) -> Response {
    let path = format!("/{taxonomy}/{slug}/");
    let term = match db::get_term_by_slug_and_taxonomy(&state.db.read_pool, slug, taxonomy).await {
        Ok(Some(t)) => t,
        Ok(None) => return render_404(state, &path).await,
        Err(e) => return error_response(state, &path, &e).await,
    };
    let limit = per_page(state);
    let page = page.max(1);
    let offset = (page - 1) * limit;
    let (posts, total) =
        match db::list_posts_by_term(&state.db.read_pool, &term.id, limit, offset).await {
            Ok(v) => v,
            Err(e) => return error_response(state, &path, &e).await,
        };
    let total_pages = if total == 0 {
        1
    } else {
        ((total + limit - 1) / limit).max(1)
    };
    let cfg = state.settings.get();
    let canonical = seo::canonical_for(&cfg.general.site_url, &path);
    let cards: Vec<Value> = posts.iter().map(|p| post_card(p, None)).collect();
    let seo_ctx = seo_context(&cfg, &term.name);
    let css_href = crate::css::active_href(&state.db.read_pool).await;
    let ctx = json!({
        "site_name": cfg.general.site_title,
        "site_description": cfg.general.site_description,
        "page_title": term.name.clone(),
        "full_title": seo_ctx.full_title,
        "google_site_verification": seo_ctx.google_site_verification,
        "bing_site_verification": seo_ctx.bing_site_verification,
        "umami_script_url": seo_ctx.umami_script_url,
        "umami_website_id": seo_ctx.umami_website_id,
        "meta_description": cfg.general.site_description,
        "canonical": canonical,
        "og_type": "website",
        "og_title": term.name.clone(),
        "og_description": cfg.general.site_description,
        "json_ld": "",
        "robots_noindex": false,
        "css_active_href": css_href,
        "term": {"name": term.name, "slug": term.slug, "taxonomy": term.taxonomy},
        "posts": cards,
        "page": page,
        "total_pages": total_pages,
    });
    match render_template(&state.templates.get(), "taxonomy.html", &ctx) {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(state, &path, &e).await,
    }
}

pub async fn category_detail(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
    Query(q): Query<PageQuery>,
) -> Response {
    taxonomy_response(&state, "category", &slug, q.page.unwrap_or(1)).await
}

pub async fn tag_detail(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
    Query(q): Query<PageQuery>,
) -> Response {
    taxonomy_response(&state, "tag", &slug, q.page.unwrap_or(1)).await
}

pub async fn series_detail(
    State(state): State<Arc<AppState>>,
    Path(slug): Path<String>,
    Query(q): Query<PageQuery>,
) -> Response {
    taxonomy_response(&state, "series", &slug, q.page.unwrap_or(1)).await
}

/// Reserved single-segment slugs that must never be resolved as series/page via the generic handler.
/// These are handled by specific routes (/post/{slug}/, /page/{slug}/, /search/, etc.)
/// or the admin SPA / 404.
fn is_reserved_slug(slug: &str) -> bool {
    matches!(
        slug,
        "page"
            | "post"
            | "note"
            | "tutorial"
            | "podcast"
            | "software"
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
            | "sitemap.xml"
            | "sitemap"
            | "robots.txt"
            | "feed.xml"
            | "atom.xml"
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
                "title": h.episode.title,
                "url": url,
                "snippet": snippet,
                "series_title": h.series_title,
                "series_slug": h.series_slug,
                "type": h.r#type,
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
    });
    match render_template(&state.templates.get(), "search.html", &ctx) {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(&state, "/search/", &e).await,
    }
}

// ── Series / Episode / Page (new model, Fase 3) ─────────────────────────────

fn episode_card(series_slug: &str, ep: &crate::models::episode::Episode) -> Value {
    json!({
        "title": ep.title,
        "slug": ep.slug,
        "number": ep.number,
        "season": ep.season,
        "summary": ep.excerpt,
        "url": crate::public::urls::episode_public_url(series_slug, &ep.slug, ep.number),
        "published_at": ep.published_at,
        "updated_at": ep.updated_at,
    })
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
            return render_series_landing(&state, &series, &path, q.page.unwrap_or(1)).await;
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
pub async fn episode_detail_public(
    State(state): State<Arc<AppState>>,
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

    render_episode_detail(&state, &series, &episode, &path).await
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
) -> Response {
    let cfg = state.settings.get();
    let per_page: i64 = 20;
    let page = page.max(1);

    let episodes = match crate::content::episode_repo::list_by_series(
        &state.db.read_pool,
        series.id,
        Some(crate::models::episode::EpisodeStatus::Published),
    )
    .await
    {
        Ok(v) => v,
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
        "page": page,
        "total_pages": total_pages,
        "total": total,
        "has_prev": has_prev,
        "has_next": has_next,
        "prev_url": if has_prev { format!("{}?page={}", path, page - 1) } else { String::new() },
        "next_url": if has_next { format!("{}?page={}", path, page + 1) } else { String::new() },
        "comments": series_comments,
        "comments_enabled": series_comments_enabled,
        "comment_action": series_comment_action,
    });

    match render_template(&state.templates.get(), "series.html", &ctx) {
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
    let created_at = thread
        .comment
        .created_at
        .format("%Y-%m-%d %H:%M UTC")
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
        "children": children,
        "is_federated": is_federated,
        "initial": initial,
    }))
}

async fn render_episode_detail(
    state: &Arc<AppState>,
    series: &crate::models::series::Series,
    episode: &crate::models::episode::Episode,
    path: &str,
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
        "og_image": Value::Null,
        "json_ld": json_ld,
        "robots_noindex": false,
        "css_active_href": css_href,
        "series": {
            "title": series.title,
            "slug": series.slug,
            "type": series.r#type.to_string(),
        },
        "episode": {
            "title": episode.title,
            "slug": episode.slug,
            "number": episode.number,
            "season": episode.season,
            "summary": episode.excerpt,
            "content_html": episode.content_html,
            "published_at": episode.published_at,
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
    });

    match render_template(&state.templates.get(), "episode.html", &ctx) {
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

    match render_template(&state.templates.get(), "detail.html", &ctx) {
        Ok(body) => html_response(body, StatusCode::OK),
        Err(e) => error_response(state, path, &e).await,
    }
}
// ── Estáticos ───────────────────────────────────────────────────────────────

pub async fn serve_static(Path(path): Path<String>) -> Response {
    match PublicAssets::get(&path) {
        Some(content) => {
            let ct = mime_guess::from_path(&path)
                .first_or_text_plain()
                .to_string();
            Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, ct)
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
    let Some(full) = crate::media::resolve_media_path(&state.config.media_dir, &path) else {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::public::templates::build_environment;

    #[test]
    fn resolve_effective_template_uses_post_template_when_valid() {
        let env = build_environment().unwrap();
        assert_eq!(
            resolve_effective_template(Some("podcast.html"), "detail.html", &env),
            "podcast.html"
        );
    }

    #[test]
    fn resolve_effective_template_falls_back_when_unresolvable() {
        let env = build_environment().unwrap();
        assert_eq!(
            resolve_effective_template(Some("no-existe.html"), "detail.html", &env),
            "detail.html"
        );
    }

    #[test]
    fn resolve_effective_template_uses_default_when_none_or_empty() {
        let env = build_environment().unwrap();
        assert_eq!(
            resolve_effective_template(None, "detail.html", &env),
            "detail.html"
        );
        assert_eq!(
            resolve_effective_template(Some(""), "detail.html", &env),
            "detail.html"
        );
        assert_eq!(
            resolve_effective_template(Some("   "), "detail.html", &env),
            "detail.html"
        );
    }
}
