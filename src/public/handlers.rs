//! Handlers HTTP públicos. Lecturas por read_pool vía `public::db`.
//! Solo se renderiza contenido `published` + `public`; resto → 404 renderizada.

use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::config::settings::RuntimeConfig;
use crate::content::models::Post;
use crate::models::EpisodeStatus;
use crate::web::AppState;

use super::db::{self, PublicListQuery};
use super::seo;
use tracing::warn;

use super::templates::{render_template, PublicAssets};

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

pub fn register_public_routes(router: Router<Arc<AppState>>) -> Router<Arc<AppState>> {
    router
        .route("/", get(home))
        .route("/post/{slug}/", get(post_detail))
        .route("/page/{slug}/", get(page_detail))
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

pub async fn home(State(state): State<Arc<AppState>>, Query(q): Query<PageQuery>) -> Response {
    let cfg = state.settings.get();
    let page = q.page.unwrap_or(1).max(1);
    let limit = per_page(&state);
    let offset = (page - 1) * limit;

    let (posts, total) = match db::list_published_public(
        &state.db.read_pool,
        &PublicListQuery {
            post_type: Some("post".to_string()),
            limit,
            offset,
        },
    )
    .await
    {
        Ok(v) => v,
        Err(e) => return error_response(&state, "/", &e).await,
    };

    let total_pages = if total == 0 {
        1
    } else {
        ((total + limit - 1) / limit).max(1)
    };
    let canonical_path = if page > 1 {
        format!("/?page={page}")
    } else {
        "/".to_string()
    };
    let canonical = seo::canonical_for(&cfg.general.site_url, &canonical_path);
    let cards: Vec<Value> = posts.iter().map(|p| post_card(p, None)).collect();
    let has_prev = page > 1;
    let has_next = page < total_pages;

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
        "posts": cards,
        "page": page,
        "total_pages": total_pages,
        "has_prev": has_prev,
        "has_next": has_next,
        "prev_url": if has_prev { format!("/?page={}", page - 1) } else { String::new() },
        "next_url": if has_next { format!("/?page={}", page + 1) } else { String::new() },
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

fn episode_public_url(
    series_type: &str,
    series_slug: &str,
    episode_slug: &str,
    episode_number: i32,
) -> String {
    match series_type {
        "post" => format!("/{}/{}/", series_slug, episode_slug),
        "podcast" => format!("/{}/episodio/{}/", series_slug, episode_number),
        _ => format!("/{}/episodio/{}/", series_slug, episode_slug),
    }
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
            let url =
                episode_public_url(&h.r#type, &h.series_slug, &h.episode.slug, h.episode.number);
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
