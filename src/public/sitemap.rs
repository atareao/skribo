//! Sitemap index (cacheado en RAM) y feeds RSS/Atom/podcast.
//!
//! - `/sitemap.xml`: índice sitemap; `/sitemap-{n}.xml`: hijos con URLs.
//! - Cache en RAM (`AppState::sitemap_cache`). Se invalida en create/update/delete
//!   de posts; la siguiente petición regenera desde BD.
//! - "Servido desde RAM sin golpear BD": cuando la caché está poblada, los handlers
//!   devuelven el XML cacheado directamente (ninguna query). El test de caché lo
//!   demuestra insertando un post por SQL por debajo (sin invalidar) y observando
//!   que la segunda respuesta es idéntica a la primera.

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use chrono::{DateTime, NaiveDateTime, Utc};
use sqlx::Row;

use crate::error::AppError;
use crate::web::AppState;

use super::seo::canonical_for;

const SITEMAP_PAGE_SIZE: usize = 500;
const FEED_LIMIT: i64 = 20;

/// Caché RAM del sitemap. Contiene el XML ya renderizado.
#[derive(Debug, Clone)]
pub struct SitemapCache {
    pub index_xml: String,
    /// (nombre, xml) en orden, p. ej. ("sitemap-1.xml", "<urlset...").
    pub children: Vec<(String, String)>,
}

#[derive(Debug, Clone)]
struct SitemapEntry {
    loc: String,
    lastmod: Option<String>,
}

#[derive(Debug, Clone)]
struct FeedItem {
    title: String,
    link: String,
    summary: String,
    published_at: Option<String>,
    updated_at: String,
    audio_url: Option<String>,
    audio_type: Option<String>,
    audio_len: Option<i64>,
    guid: Option<String>,
}

pub async fn invalidate(state: &AppState) {
    let mut guard = state.sitemap_cache.write().await;
    *guard = None;
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // XML 1.0: solo #x9, #xA, #xD y >= #x20 son válidos. Descarta controles C0.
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

fn post_url_for(post_type: &str, slug: &str) -> String {
    match post_type {
        "post" => format!("/post/{slug}/"),
        "page" => format!("/page/{slug}/"),
        "note" => format!("/note/{slug}/"),
        "podcast" => format!("/podcast/{slug}/"),
        "software" => format!("/software/{slug}/"),
        "tutorial" => format!("/tutorial/{slug}/"),
        // capítulos sin contexto de tutorial no se listan en sitemap plano
        "chapter" => format!("/post/{slug}/"),
        _ => format!("/post/{slug}/"),
    }
}

fn parse_dt(s: &str) -> Option<DateTime<Utc>> {
    // Formato almacenado: "YYYY-MM-DD HH:MM:SS" (SQLite datetime('now'))
    if let Ok(ndt) = NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S") {
        return Some(DateTime::<Utc>::from_naive_utc_and_offset(ndt, Utc));
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&Utc));
    }
    None
}

fn to_rfc3339(s: &str) -> Option<String> {
    parse_dt(s).map(|dt| dt.to_rfc3339())
}

fn to_rfc2822(s: &str) -> Option<String> {
    parse_dt(s).map(|dt| dt.format("%a, %d %b %Y %H:%M:%S +0000").to_string())
}

async fn load_sitemap_entries(state: &AppState) -> Result<Vec<SitemapEntry>, AppError> {
    let site_url = state.settings.get().general.site_url.clone();
    let rows = sqlx::query(
        "SELECT slug, post_type, published_at, updated_at \
         FROM posts \
         WHERE status = 'published' AND visibility = 'public' \
           AND post_type != 'chapter' \
         ORDER BY COALESCE(published_at, created_at) DESC, id DESC",
    )
    .fetch_all(&state.db.read_pool)
    .await
    .map_err(AppError::Database)?;

    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        let slug: String = row.try_get("slug").unwrap_or_default();
        let post_type: String = row.try_get("post_type").unwrap_or_default();
        let published_at: Option<String> = row.try_get("published_at").ok().flatten();
        let updated_at: String = row.try_get("updated_at").unwrap_or_default();
        let path = post_url_for(&post_type, &slug);
        let loc = canonical_for(&site_url, &path);
        let lastmod = to_rfc3339(published_at.as_deref().unwrap_or(&updated_at))
            .or_else(|| to_rfc3339(&updated_at));
        entries.push(SitemapEntry { loc, lastmod });
    }
    Ok(entries)
}

fn build_sitemap_cache(entries: &[SitemapEntry], site_url: &str) -> SitemapCache {
    // Dividir en páginas. Esquema de rutas:
    //   índice:  /sitemap.xml
    //   hijos:   /sitemap/1.xml, /sitemap/2.xml, ...
    // (ficheros con extensión: exentos del middleware de barra final)
    let mut children: Vec<(String, String)> = Vec::new();
    if entries.is_empty() {
        let xml = render_urlset(&[]);
        children.push(("1.xml".to_string(), xml));
    } else {
        for (i, chunk) in entries.chunks(SITEMAP_PAGE_SIZE).enumerate() {
            let name = format!("{}.xml", i + 1);
            let xml = render_urlset(chunk);
            children.push((name, xml));
        }
    }

    let mut index = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for (name, _) in &children {
        // URL absoluta al hijo; no pasa por canonical_for para no forzar barra final.
        let base = site_url.trim_end_matches('/');
        let loc = format!("{base}/sitemap/{name}");
        index.push_str("  <sitemap><loc>");
        index.push_str(&xml_escape(&loc));
        index.push_str("</loc></sitemap>\n");
    }
    index.push_str("</sitemapindex>\n");

    SitemapCache {
        index_xml: index,
        children,
    }
}

fn render_urlset(entries: &[SitemapEntry]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n",
    );
    for e in entries {
        out.push_str("  <url><loc>");
        out.push_str(&xml_escape(&e.loc));
        out.push_str("</loc>");
        if let Some(ref lm) = e.lastmod {
            out.push_str("<lastmod>");
            out.push_str(&xml_escape(lm));
            out.push_str("</lastmod>");
        }
        out.push_str("</url>\n");
    }
    out.push_str("</urlset>\n");
    out
}

async fn ensure_sitemap_cache(state: &Arc<AppState>) -> Result<SitemapCache, AppError> {
    // Fast path: servir desde RAM sin golpear BD.
    {
        let guard = state.sitemap_cache.read().await;
        if let Some(cache) = guard.as_ref() {
            return Ok(cache.clone());
        }
    }
    // Miss: construir desde BD y guardar.
    let entries = load_sitemap_entries(state).await?;
    let site_url = state.settings.get().general.site_url.clone();
    let cache = build_sitemap_cache(&entries, &site_url);
    let mut guard = state.sitemap_cache.write().await;
    // doble-check
    if let Some(existing) = guard.as_ref() {
        return Ok(existing.clone());
    }
    *guard = Some(cache.clone());
    Ok(cache)
}

pub async fn sitemap_index(State(state): State<Arc<AppState>>) -> Response {
    match ensure_sitemap_cache(&state).await {
        Ok(cache) => xml_response(cache.index_xml),
        Err(e) => {
            tracing::error!(error = %e, "sitemap index error");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

pub async fn sitemap_child(
    State(state): State<Arc<AppState>>,
    Path(file): Path<String>,
) -> Response {
    // Solo aceptamos `{n}.xml` (p. ej. "1.xml").
    let is_valid = file.ends_with(".xml")
        && file
            .trim_end_matches(".xml")
            .chars()
            .all(|c| c.is_ascii_digit())
        && !file.trim_end_matches(".xml").is_empty();
    if !is_valid {
        return StatusCode::NOT_FOUND.into_response();
    }
    match ensure_sitemap_cache(&state).await {
        Ok(cache) => {
            if let Some((_, xml)) = cache.children.iter().find(|(n, _)| n == &file) {
                xml_response(xml.clone())
            } else {
                StatusCode::NOT_FOUND.into_response()
            }
        }
        Err(e) => {
            tracing::error!(error = %e, "sitemap child error");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

// ── Feeds ───────────────────────────────────────────────────────────────────

async fn load_feed_items(state: &AppState, podcast_only: bool) -> Result<Vec<FeedItem>, AppError> {
    let site_url = state.settings.get().general.site_url.clone();
    let sql = if podcast_only {
        "SELECT p.slug, p.post_type, p.title, p.summary, p.published_at, p.updated_at, \
                pe.audio_url, pe.audio_type, pe.duration_seconds, pe.guid \
         FROM posts p \
         JOIN podcast_episodes pe ON pe.post_id = p.id \
         WHERE p.status = 'published' AND p.visibility = 'public' AND p.post_type = 'podcast' \
         ORDER BY COALESCE(p.published_at, p.created_at) DESC, p.id DESC \
         LIMIT ?"
            .to_string()
    } else {
        "SELECT p.slug, p.post_type, p.title, p.summary, p.published_at, p.updated_at, \
                NULL as audio_url, NULL as audio_type, NULL as duration_seconds, NULL as guid \
         FROM posts p \
         WHERE p.status = 'published' AND p.visibility = 'public' \
         ORDER BY COALESCE(p.published_at, p.created_at) DESC, p.id DESC \
         LIMIT ?"
            .to_string()
    };

    let rows = sqlx::query(&sql)
        .bind(FEED_LIMIT)
        .fetch_all(&state.db.read_pool)
        .await
        .map_err(AppError::Database)?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let slug: String = row.try_get("slug").unwrap_or_default();
        let post_type: String = row.try_get("post_type").unwrap_or_default();
        let title: String = row.try_get("title").unwrap_or_default();
        let summary: Option<String> = row.try_get("summary").ok().flatten();
        let published_at: Option<String> = row.try_get("published_at").ok().flatten();
        let updated_at: String = row.try_get("updated_at").unwrap_or_default();
        let audio_url: Option<String> = row.try_get("audio_url").ok().flatten();
        let audio_type: Option<String> = row.try_get("audio_type").ok().flatten();
        let duration: Option<i64> = row.try_get("duration_seconds").ok();
        let guid: Option<String> = row.try_get("guid").ok().flatten();

        let link = canonical_for(&site_url, &post_url_for(&post_type, &slug));
        items.push(FeedItem {
            title,
            link,
            summary: summary.unwrap_or_default(),
            published_at,
            updated_at,
            audio_url,
            audio_type,
            audio_len: duration,
            guid,
        });
    }
    Ok(items)
}

pub async fn rss_feed(State(state): State<Arc<AppState>>) -> Response {
    let cfg = state.settings.get();
    let site_url = cfg.general.site_url.clone();
    let title = cfg.general.site_title.clone();
    let description = cfg.general.site_description.clone();
    drop(cfg);

    let items = match load_feed_items(&state, false).await {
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
        out.push_str("  <item>\n");
        out.push_str(&format!("    <title>{}</title>\n", xml_escape(&item.title)));
        out.push_str(&format!("    <link>{}</link>\n", xml_escape(&item.link)));
        out.push_str(&format!(
            "    <guid isPermaLink=\"true\">{}</guid>\n",
            xml_escape(&item.link)
        ));
        if let Some(date) = item.published_at.as_deref().and_then(to_rfc2822) {
            out.push_str(&format!("    <pubDate>{}</pubDate>\n", xml_escape(&date)));
        } else if let Some(date) = to_rfc2822(&item.updated_at) {
            out.push_str(&format!("    <pubDate>{}</pubDate>\n", xml_escape(&date)));
        }
        if !item.summary.is_empty() {
            out.push_str(&format!(
                "    <description>{}</description>\n",
                xml_escape(&item.summary)
            ));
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

    let items = match load_feed_items(&state, false).await {
        Ok(v) => v,
        Err(e) => {
            tracing::error!(error = %e, "atom feed error");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let updated = items
        .first()
        .and_then(|i| to_rfc3339(i.published_at.as_deref().unwrap_or(&i.updated_at)))
        .unwrap_or_else(|| Utc::now().to_rfc3339());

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
        out.push_str("  <entry>\n");
        out.push_str(&format!("    <title>{}</title>\n", xml_escape(&item.title)));
        out.push_str(&format!(
            "    <link href=\"{}\" />\n",
            xml_escape(&item.link)
        ));
        out.push_str(&format!("    <id>{}</id>\n", xml_escape(&item.link)));
        let upd = to_rfc3339(item.published_at.as_deref().unwrap_or(&item.updated_at))
            .unwrap_or_else(|| updated.clone());
        out.push_str(&format!("    <updated>{}</updated>\n", xml_escape(&upd)));
        if !item.summary.is_empty() {
            out.push_str(&format!(
                "    <summary>{}</summary>\n",
                xml_escape(&item.summary)
            ));
        }
        out.push_str("  </entry>\n");
    }
    out.push_str("</feed>\n");
    xml_response(out)
}

pub async fn podcast_feed(State(state): State<Arc<AppState>>) -> Response {
    let cfg = state.settings.get();
    let site_url = cfg.general.site_url.clone();
    let title = cfg.general.site_title.clone();
    let description = cfg.general.site_description.clone();
    let author = cfg.general.author_name.clone();
    drop(cfg);

    let items = match load_feed_items(&state, true).await {
        Ok(v) => v,
        Err(e) => {
            tracing::error!(error = %e, "podcast feed error");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    };

    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" xmlns:atom=\"http://www.w3.org/2005/Atom\">\n<channel>\n",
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
        "  <itunes:author>{}</itunes:author>\n",
        xml_escape(&author)
    ));
    out.push_str(&format!(
        "  <atom:link href=\"{}\" rel=\"self\" type=\"application/rss+xml\" />\n",
        xml_escape(canonical_for(&site_url, "/podcast/feed.xml").trim_end_matches('/'))
    ));

    for item in &items {
        out.push_str("  <item>\n");
        out.push_str(&format!("    <title>{}</title>\n", xml_escape(&item.title)));
        out.push_str(&format!("    <link>{}</link>\n", xml_escape(&item.link)));
        let guid = item.guid.clone().unwrap_or_else(|| item.link.clone());
        out.push_str(&format!(
            "    <guid isPermaLink=\"false\">{}</guid>\n",
            xml_escape(&guid)
        ));
        if let Some(date) = item.published_at.as_deref().and_then(to_rfc2822) {
            out.push_str(&format!("    <pubDate>{}</pubDate>\n", xml_escape(&date)));
        }
        if !item.summary.is_empty() {
            out.push_str(&format!(
                "    <description>{}</description>\n",
                xml_escape(&item.summary)
            ));
        }
        if let Some(ref audio) = item.audio_url {
            let mime = item.audio_type.as_deref().unwrap_or("audio/mpeg");
            let len = item.audio_len.unwrap_or(0);
            out.push_str(&format!(
                "    <enclosure url=\"{}\" length=\"{}\" type=\"{}\" />\n",
                xml_escape(audio),
                len,
                xml_escape(mime)
            ));
        }
        out.push_str("  </item>\n");
    }
    out.push_str("</channel>\n</rss>\n");
    xml_response(out)
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_escape_handles_special_chars() {
        let raw = "A <b> & \"c\" 'd' ]]> fin";
        let escaped = xml_escape(raw);
        assert_eq!(
            escaped,
            "A &lt;b&gt; &amp; &quot;c&quot; &apos;d&apos; ]]&gt; fin"
        );
        assert!(!escaped.contains("<b>"));
        assert!(!escaped.contains('&') || !escaped.contains("& ") && escaped.contains("&amp;"));
        // debe ser parseable como XML dentro de un elemento
        let doc = format!("<root><title>{escaped}</title></root>");
        let mut reader = quick_xml::Reader::from_str(&doc);
        loop {
            match reader.read_event() {
                Ok(quick_xml::events::Event::Eof) => break,
                Ok(_) => {}
                Err(e) => panic!("XML escapado inválido: {e} ({doc})"),
            }
        }
    }

    #[test]
    fn build_sitemap_cache_produces_index_and_children() {
        let entries = vec![SitemapEntry {
            loc: "https://example.com/post/hola/".to_string(),
            lastmod: Some("2026-01-01T00:00:00+00:00".to_string()),
        }];
        let cache = build_sitemap_cache(&entries, "https://example.com");
        assert!(cache.index_xml.contains("sitemapindex"));
        assert!(cache
            .index_xml
            .contains("https://example.com/sitemap/1.xml"));
        assert_eq!(cache.children.len(), 1);
        assert_eq!(cache.children[0].0, "1.xml");
        assert!(cache.children[0].1.contains("<urlset"));
        assert!(cache.children[0]
            .1
            .contains("https://example.com/post/hola/"));
    }
}
