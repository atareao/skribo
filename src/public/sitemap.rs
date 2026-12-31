//! Sitemap index (generado bajo demanda) y feeds RSS/Atom/podcast.
//!
//! - `/sitemap.xml`: índice sitemap; `/sitemap/<serie>.xml`: episodios de la serie;
//!   `/sitemap/pages.xml`: páginas publicadas.
//! - Feeds: `/feed.xml` (RSS cross-series), `/atom.xml` (Atom cross-series),
//!   `/<serie>.xml` (podcast feed por serie, servido desde el fallback público).
//! - La caché RAM legacy se retiró (generación bajo demanda). `invalidate` queda como no-op
//!   para no romper call-sites; `SitemapCache` se conserva por compatibilidad de tipo.

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};

use crate::content::episode_repo::{self, EpisodeWithSeries};
use crate::content::page_repo;
use crate::content::series_repo;
use crate::error::AppError;
use crate::models::episode::EpisodeStatus;
use crate::models::page::PageStatus;
use crate::models::series::{SeriesStatus, SeriesType};
use crate::public::urls::episode_public_url;
use crate::web::AppState;

use super::seo::canonical_for;

/// No-op: la caché RAM del sitemap se retiró; se genera bajo demanda.
/// Se mantiene como API pública por compatibilidad de call-sites (p. ej. MCP).
#[allow(dead_code)]
pub async fn invalidate(_state: &AppState) {}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // XML 1.0: solo #x9, #xA, #xD y >= #x20 son válidos.
            c if (c as u32) < 0x20 && !matches!(c, '\t' | '\n' | '\r') => {}
            _ => out.push(ch),
        }
    }
    out
}

fn xml_response(body: String) -> Response {
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .body(axum::body::Body::from(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

fn parse_dt(s: &str) -> Option<chrono::DateTime<chrono::Utc>> {
    if let Ok(ndt) = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S") {
        return Some(chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(
            ndt,
            chrono::Utc,
        ));
    }
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&chrono::Utc));
    }
    None
}

fn to_rfc3339(s: &str) -> Option<String> {
    parse_dt(s).map(|dt| dt.to_rfc3339())
}

fn to_rfc2822(s: &str) -> Option<String> {
    parse_dt(s).map(|dt| dt.format("%a, %d %b %Y %H:%M:%S +0000").to_string())
}

fn format_dt_rfc3339(dt: chrono::DateTime<chrono::Utc>) -> String {
    dt.to_rfc3339()
}

fn format_dt_rfc2822(dt: chrono::DateTime<chrono::Utc>) -> String {
    dt.format("%a, %d %b %Y %H:%M:%S +0000").to_string()
}

fn abs_url(site_url: &str, path: &str) -> String {
    canonical_for(site_url, path)
}

// ── Sitemaps ────────────────────────────────────────────────────────────────

pub async fn sitemap_index(State(state): State<Arc<AppState>>) -> Response {
    let site_url = state.settings.get().general.site_url.clone();
    let series = match series_repo::list(
        &state.db.read_pool,
        None,
        Some(SeriesStatus::Published),
        None,
        None,
        None,
    )
    .await
    {
        Ok((v, _total)) => v,
        Err(e) => {
            tracing::error!(error = %e, "sitemap index error");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for s in &series {
        let loc = format!("{}/sitemap/{}.xml", site_url.trim_end_matches('/'), s.slug);
        out.push_str("  <sitemap><loc>");
        out.push_str(&xml_escape(&loc));
        out.push_str("</loc></sitemap>\n");
    }
    // Páginas: siempre incluir la entrada (el hijo responde 200 aunque esté vacío).
    let pages_loc = format!("{}/sitemap/pages.xml", site_url.trim_end_matches('/'));
    out.push_str("  <sitemap><loc>");
    out.push_str(&xml_escape(&pages_loc));
    out.push_str("</loc></sitemap>\n");
    out.push_str("</sitemapindex>\n");
    xml_response(out)
}

pub async fn sitemap_child(
    State(state): State<Arc<AppState>>,
    Path(file): Path<String>,
) -> Response {
    if !file.ends_with(".xml") {
        return StatusCode::NOT_FOUND.into_response();
    }
    let slug = file.trim_end_matches(".xml");
    if slug.is_empty() || slug.contains('/') {
        return StatusCode::NOT_FOUND.into_response();
    }
    if slug == "pages" {
        return sitemap_pages(&state).await;
    }
    sitemap_series(&state, slug).await
}

async fn sitemap_pages(state: &Arc<AppState>) -> Response {
    let site_url = state.settings.get().general.site_url.clone();
    let pages = match page_repo::list(&state.db.read_pool, Some(PageStatus::Published)).await {
        Ok(v) => v,
        Err(e) => {
            tracing::error!(error = %e, "sitemap pages error");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for p in &pages {
        let loc = abs_url(&site_url, &format!("/{}/", p.slug));
        out.push_str("  <url><loc>");
        out.push_str(&xml_escape(&loc));
        out.push_str("</loc>");
        let lastmod = format_dt_rfc3339(p.updated_at);
        out.push_str("<lastmod>");
        out.push_str(&xml_escape(&lastmod));
        out.push_str("</lastmod>");
        out.push_str("</url>\n");
    }
    out.push_str("</urlset>\n");
    xml_response(out)
}

async fn sitemap_series(state: &Arc<AppState>, slug: &str) -> Response {
    let site_url = state.settings.get().general.site_url.clone();
    let series = match series_repo::get_by_slug(&state.db.read_pool, slug).await {
        Ok(s) if s.status == SeriesStatus::Published => s,
        Ok(_) | Err(AppError::NotFound(_)) => return StatusCode::NOT_FOUND.into_response(),
        Err(e) => {
            tracing::error!(error = %e, "sitemap series error");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let episodes = match episode_repo::list_by_series(
        &state.db.read_pool,
        series.id,
        episode_repo::EpisodeListFilter {
            status: Some(EpisodeStatus::Published),
            ..Default::default()
        },
    )
    .await
    {
        Ok((v, _total)) => v,
        Err(e) => {
            tracing::error!(error = %e, "sitemap series episodes error");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for ep in &episodes {
        let loc = abs_url(
            &site_url,
            &episode_public_url(&series.slug, &ep.slug, ep.number),
        );
        out.push_str("  <url><loc>");
        out.push_str(&xml_escape(&loc));
        out.push_str("</loc>");
        // lastmod: prefer updated_at, fallback published_at.
        let lastmod = to_rfc3339(&ep.updated_at).or_else(|| ep.published_at.map(format_dt_rfc3339));
        if let Some(lm) = lastmod {
            out.push_str("<lastmod>");
            out.push_str(&xml_escape(&lm));
            out.push_str("</lastmod>");
        }
        out.push_str("</url>\n");
    }
    out.push_str("</urlset>\n");
    xml_response(out)
}

// ── Feeds ───────────────────────────────────────────────────────────────────

async fn load_recent_episodes(
    state: &AppState,
    limit: i64,
) -> Result<Vec<EpisodeWithSeries>, AppError> {
    let page = episode_repo::list_recent_published(&state.db.read_pool, limit, 0).await?;
    Ok(page.items)
}

pub async fn rss_feed(State(state): State<Arc<AppState>>) -> Response {
    let cfg = state.settings.get();
    let site_url = cfg.general.site_url.clone();
    let title = cfg.general.site_title.clone();
    let description = cfg.general.site_description.clone();
    drop(cfg);

    let items = match load_recent_episodes(&state, 20).await {
        Ok(v) => v,
        Err(e) => {
            tracing::error!(error = %e, "rss feed error");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <rss version=\"2.0\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\n<channel>\n",
    );
    out.push_str(&format!("  <title>{}</title>\n", xml_escape(&title)));
    out.push_str(&format!(
        "  <link>{}</link>\n",
        xml_escape(&canonical_for(&site_url, "/"))
    ));
    out.push_str(&format!(
        "  <description>{}</description>\n",
        xml_escape(&description)
    ));
    out.push_str(&format!(
        "  <atom:link href=\"{}\" rel=\"self\" type=\"application/rss+xml\" />\n",
        xml_escape(canonical_for(&site_url, "/feed.xml").trim_end_matches('/'))
    ));

    for item in &items {
        let link = abs_url(
            &site_url,
            &episode_public_url(&item.series_slug, &item.episode.slug, item.episode.number),
        );
        out.push_str("  <item>\n");
        out.push_str(&format!(
            "    <title>{}</title>\n",
            xml_escape(&item.episode.title)
        ));
        out.push_str(&format!("    <link>{}</link>\n", xml_escape(&link)));
        out.push_str(&format!(
            "    <guid isPermaLink=\"true\">{}</guid>\n",
            xml_escape(&link)
        ));
        if let Some(pub_at) = item.episode.published_at {
            out.push_str(&format!(
                "    <pubDate>{}</pubDate>\n",
                xml_escape(&format_dt_rfc2822(pub_at))
            ));
        } else if let Some(date) = to_rfc2822(&item.episode.updated_at) {
            out.push_str(&format!("    <pubDate>{}</pubDate>\n", xml_escape(&date)));
        }
        if let Some(ref summary) = item.episode.excerpt {
            if !summary.is_empty() {
                out.push_str(&format!(
                    "    <description>{}</description>\n",
                    xml_escape(summary)
                ));
            }
        }
        out.push_str("  </item>\n");
    }
    out.push_str("</channel>\n</rss>\n");
    xml_response(out)
}

pub async fn atom_feed(State(state): State<Arc<AppState>>) -> Response {
    let cfg = state.settings.get();
    let site_url = cfg.general.site_url.clone();
    let title = cfg.general.site_title.clone();
    drop(cfg);

    let items = match load_recent_episodes(&state, 20).await {
        Ok(v) => v,
        Err(e) => {
            tracing::error!(error = %e, "atom feed error");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let updated = items
        .first()
        .and_then(|i| {
            i.episode
                .published_at
                .map(format_dt_rfc3339)
                .or_else(|| to_rfc3339(&i.episode.updated_at))
        })
        .unwrap_or_else(|| chrono::Utc::now().to_rfc3339());

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <feed xmlns=\"http://www.w3.org/2005/Atom\">\n",
    );
    out.push_str(&format!("  <title>{}</title>\n", xml_escape(&title)));
    out.push_str(&format!(
        "  <id>{}</id>\n",
        xml_escape(&canonical_for(&site_url, "/"))
    ));
    out.push_str(&format!("  <updated>{}</updated>\n", xml_escape(&updated)));
    out.push_str(&format!(
        "  <link href=\"{}\" rel=\"alternate\" />\n",
        xml_escape(&canonical_for(&site_url, "/"))
    ));
    out.push_str(&format!(
        "  <link href=\"{}\" rel=\"self\" type=\"application/atom+xml\" />\n",
        xml_escape(canonical_for(&site_url, "/atom.xml").trim_end_matches('/'))
    ));

    for item in &items {
        let link = abs_url(
            &site_url,
            &episode_public_url(&item.series_slug, &item.episode.slug, item.episode.number),
        );
        out.push_str("  <entry>\n");
        out.push_str(&format!(
            "    <title>{}</title>\n",
            xml_escape(&item.episode.title)
        ));
        out.push_str(&format!("    <link href=\"{}\" />\n", xml_escape(&link)));
        out.push_str(&format!("    <id>{}</id>\n", xml_escape(&link)));
        let upd = item
            .episode
            .published_at
            .map(format_dt_rfc3339)
            .or_else(|| to_rfc3339(&item.episode.updated_at))
            .unwrap_or_else(|| updated.clone());
        out.push_str(&format!("    <updated>{}</updated>\n", xml_escape(&upd)));
        if let Some(ref summary) = item.episode.excerpt {
            if !summary.is_empty() {
                out.push_str(&format!("    <summary>{}</summary>\n", xml_escape(summary)));
            }
        }
        out.push_str("  </entry>\n");
    }
    out.push_str("</feed>\n");
    xml_response(out)
}

/// Feed iTunes por serie (podcast). Devuelve `Some(Response)` si la serie existe,
/// es publicada y es de tipo podcast; `None` en caso contrario (para que el fallback
/// continúe con redirects/404).
pub async fn series_podcast_feed(state: &Arc<AppState>, slug: &str) -> Option<Response> {
    let series = match series_repo::get_by_slug(&state.db.read_pool, slug).await {
        Ok(s) => s,
        Err(AppError::NotFound(_)) => return None,
        Err(e) => {
            tracing::error!(error = %e, "podcast feed series lookup error");
            return Some(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        }
    };
    if series.status != SeriesStatus::Published || series.r#type != SeriesType::Podcast {
        return None;
    }

    let episodes = match episode_repo::list_by_series(
        &state.db.read_pool,
        series.id,
        episode_repo::EpisodeListFilter {
            status: Some(EpisodeStatus::Published),
            ..Default::default()
        },
    )
    .await
    {
        Ok((v, _total)) => v,
        Err(e) => {
            tracing::error!(error = %e, "podcast feed episodes error");
            return Some(StatusCode::INTERNAL_SERVER_ERROR.into_response());
        }
    };

    let cfg = state.settings.get();
    let site_url = cfg.general.site_url.clone();
    let site_title = cfg.general.site_title.clone();
    let site_description = cfg.general.site_description.clone();
    let author = cfg.general.author_name.clone();
    drop(cfg);

    let channel_title = if series.title.is_empty() {
        site_title
    } else {
        series.title.clone()
    };
    let channel_description = series
        .description
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(site_description);
    let self_link = format!("{}/{}.xml", site_url.trim_end_matches('/'), series.slug);

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\n<channel>\n",
    );
    out.push_str(&format!(
        "  <title>{}</title>\n",
        xml_escape(&channel_title)
    ));
    out.push_str(&format!(
        "  <link>{}</link>\n",
        xml_escape(&canonical_for(&site_url, &format!("/{}/", series.slug)))
    ));
    out.push_str(&format!(
        "  <description>{}</description>\n",
        xml_escape(&channel_description)
    ));
    out.push_str(&format!(
        "  <itunes:author>{}</itunes:author>\n",
        xml_escape(&author)
    ));
    out.push_str(&format!(
        "  <atom:link href=\"{}\" rel=\"self\" type=\"application/rss+xml\" />\n",
        xml_escape(&self_link)
    ));

    for ep in &episodes {
        let link = abs_url(
            &site_url,
            &episode_public_url(&series.slug, &ep.slug, ep.number),
        );
        out.push_str("  <item>\n");
        out.push_str(&format!("    <title>{}</title>\n", xml_escape(&ep.title)));
        out.push_str(&format!("    <link>{}</link>\n", xml_escape(&link)));

        let guid = ep
            .meta
            .audio
            .as_ref()
            .and_then(|a| a.guid.clone())
            .unwrap_or_else(|| link.clone());
        out.push_str(&format!(
            "    <guid isPermaLink=\"false\">{}</guid>\n",
            xml_escape(&guid)
        ));

        if let Some(pub_at) = ep.published_at {
            out.push_str(&format!(
                "    <pubDate>{}</pubDate>\n",
                xml_escape(&format_dt_rfc2822(pub_at))
            ));
        } else if let Some(date) = to_rfc2822(&ep.updated_at) {
            out.push_str(&format!("    <pubDate>{}</pubDate>\n", xml_escape(&date)));
        }

        if let Some(ref summary) = ep.excerpt {
            if !summary.is_empty() {
                out.push_str(&format!(
                    "    <description>{}</description>\n",
                    xml_escape(summary)
                ));
            }
        }

        if let Some(ref audio) = ep.meta.audio {
            let url = xml_escape(&audio.url);
            let mime = xml_escape(audio.mime.as_deref().unwrap_or("audio/mpeg"));
            let len = audio.size_bytes.unwrap_or(0);
            out.push_str(&format!(
                "    <enclosure url=\"{}\" length=\"{}\" type=\"{}\" />\n",
                url, len, mime
            ));
            if let Some(duration) = audio.duration {
                out.push_str(&format!(
                    "    <itunes:duration>{}</itunes:duration>\n",
                    duration
                ));
            }
        }

        out.push_str(&format!(
            "    <itunes:episode>{}</itunes:episode>\n",
            ep.number
        ));
        out.push_str(&format!(
            "    <itunes:season>{}</itunes:season>\n",
            ep.season
        ));
        out.push_str("  </item>\n");
    }

    out.push_str("</channel>\n</rss>\n");
    Some(xml_response(out))
}

// ── Robots y podcast legacy (mantenidos para compatibilidad de rutas) ─────────

pub async fn robots_txt(State(state): State<Arc<AppState>>) -> Response {
    let cfg = state.settings.get();
    let body = if !cfg.seo.robots_txt.trim().is_empty() {
        let mut custom = cfg.seo.robots_txt.clone();
        if !custom.ends_with('\n') {
            custom.push('\n');
        }
        custom
    } else {
        let site_url = cfg.general.site_url.clone();
        let sitemap_url = {
            let u = canonical_for(&site_url, "/sitemap.xml");
            u.trim_end_matches('/').to_string()
        };
        format!("User-agent: *\nAllow: /\nSitemap: {sitemap_url}\n")
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(axum::body::Body::from(body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

// Nota: `sitemap_cache` y `ensure_sitemap_cache` retirados; `invalidate` es no-op arriba.
