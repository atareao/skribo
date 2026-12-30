//! SEO on-page y JSON-LD para Model B (series/episodes/pages).
//! Los valores de sitio/autor se fundamentan en `settings.general.*`.

use serde_json::{json, Value};
use sqlx::Row;

use crate::models::episode::Episode;
use crate::models::page::Page;
use crate::models::series::{Series, SeriesType};

/// Serializa JSON-LD y lo hace seguro para incrustar dentro de
/// `<script type="application/ld+json">...</script>`.
///
/// `serde_json` no escapa `<`, `>` ni `&`, por lo que un valor como
/// `</script><script>...` rompería el contexto del script y permitiría XSS.
/// Escapamos esos bytes (y los separadores de línea Unicode U+2028/U+2029)
/// a secuencias `\uXXXX`, que son JSON válido y no pueden cerrar la etiqueta.
#[allow(dead_code)] // API pública de SEO (Model B): retenida para el render público.
pub fn json_ld_to_html_string(value: &Value) -> String {
    let mut s = serde_json::to_string(value).unwrap_or_else(|_| "{}".to_string());
    if s.contains('<')
        || s.contains('>')
        || s.contains('&')
        || s.contains('\u{2028}')
        || s.contains('\u{2029}')
    {
        let mut escaped = String::with_capacity(s.len());
        for ch in s.chars() {
            match ch {
                '<' => escaped.push_str("\\u003c"),
                '>' => escaped.push_str("\\u003e"),
                '&' => escaped.push_str("\\u0026"),
                '\u{2028}' => escaped.push_str("\\u2028"),
                '\u{2029}' => escaped.push_str("\\u2029"),
                _ => escaped.push(ch),
            }
        }
        s = escaped;
    }
    s
}

fn percent_encode_with(path: &str, extra_safe: &[u8]) -> String {
    // Codifica bytes no seguros para URL, preservando el conjunto seguro dado.
    // Los slugs validados ya son [a-z0-9-], así que esto es defensa en
    // profundidad (p. ej. filas heredadas / insertadas fuera del CRUD).
    let mut out = String::with_capacity(path.len());
    for b in path.bytes() {
        let safe = b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'~')
            || extra_safe.contains(&b);
        if safe {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_upper((b >> 4) & 0x0f));
            out.push(hex_upper(b & 0x0f));
        }
    }
    out
}

fn hex_upper(n: u8) -> char {
    match n {
        0..=9 => (b'0' + n) as char,
        10..=15 => (b'A' + (n - 10)) as char,
        _ => '0',
    }
}

pub fn absolute_url(site_url: &str, path: &str) -> String {
    // El origen (general.site_url, configurable por el admin) se sanitiza:
    // ningún byte puede romper el atributo HTML que lo emitirá.
    let base_raw = site_url.trim_end_matches('/');
    let base = percent_encode_with(base_raw, b"://");
    let p = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    // Path y query se codifican por separado: '?'/'='/'&' de la query
    // (paginación interna ?page=N) deben permanecer literales.
    let (path_part, query) = match p.split_once('?') {
        Some((pp, q)) => (pp, Some(q)),
        None => (p.as_str(), None),
    };
    let mut url = format!("{base}{}", percent_encode_with(path_part, b"/"));
    if let Some(q) = query {
        url.push('?');
        url.push_str(&percent_encode_with(q, b"=&"));
    }
    url
}

pub fn canonical_for(site_url: &str, path: &str) -> String {
    let mut url = absolute_url(site_url, path);
    // Rutas públicas terminan en / (invariante de URL). Aseguramos canonical coherente.
    if !url.ends_with('/') && !url.rsplit('/').next().unwrap_or("").contains('.') {
        url.push('/');
    }
    url
}

/// Plantilla de título por defecto: `{page_title} - {site_name}`.
pub const DEFAULT_TITLE_TEMPLATE: &str = "{page_title} - {site_name}";

/// Compone el `<title>` final aplicando la plantilla configurable.
///
/// - `page_title` vacío o solo espacios → solo `site_name` (home sin duplicado).
/// - Plantilla inválida (vacía tras trim, sin `{page_title}` o sin `{site_name}`,
///   o con CR/LF) → se usa [`DEFAULT_TITLE_TEMPLATE`].
/// - La plantilla se trimmea antes de sustituir los placeholders.
pub fn compose_title(template: &str, page_title: &str, site_name: &str) -> String {
    if page_title.trim().is_empty() {
        return site_name.to_string();
    }
    let trimmed = template.trim();
    let effective = if trimmed.is_empty()
        || !trimmed.contains("{page_title}")
        || !trimmed.contains("{site_name}")
        || trimmed.contains('\r')
        || trimmed.contains('\n')
    {
        DEFAULT_TITLE_TEMPLATE
    } else {
        trimmed
    };
    effective
        .replace("{page_title}", page_title)
        .replace("{site_name}", site_name)
}

/// Validador conservador de tokens de verificación (Google/Bing).
/// Rechaza vacíos y cualquier espacio/control o `` <>"' `` que pudiera
/// romper el atributo HTML donde se emite.
pub fn is_valid_verification_token(token: &str) -> bool {
    !token.is_empty()
        && token
            .chars()
            .all(|c| !c.is_whitespace() && !c.is_control() && !matches!(c, '<' | '>' | '"' | '\''))
}

/// Validador de URL del script de Umami: debe ser URL http/https parseable.
pub fn is_valid_umami_script_url(url: &str) -> bool {
    if url.is_empty()
        || url
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '<' | '>' | '"' | '\''))
    {
        return false;
    }
    match url::Url::parse(url) {
        Ok(parsed) => matches!(parsed.scheme(), "http" | "https") && parsed.host().is_some(),
        Err(_) => false,
    }
}

/// Genera JSON-LD para un episodio según el tipo de serie.
/// Delega en `crate::json_ld::generate_json_ld` (Model B source of truth).
#[allow(dead_code)] // API pública de SEO (Model B): retenida para el render público.
pub fn json_ld_for_episode(series: &Series, episode: &Episode) -> String {
    crate::json_ld::generate_json_ld(series, episode)
}

/// Genera JSON-LD para una página (WebPage).
#[allow(dead_code)] // API pública de SEO (Model B): retenida para el render público.
pub fn json_ld_for_page(page: &Page, site_url: &str) -> String {
    let canonical = canonical_for(site_url, &format!("/{}/", page.slug));
    let obj = json!({
        "@context": "https://schema.org",
        "@type": "WebPage",
        "name": page.title,
        "description": page.seo_description.clone().unwrap_or_default(),
        "url": canonical,
    });
    json_ld_to_html_string(&obj)
}

/// Genera JSON-LD para la landing de una serie (ItemList).
#[allow(dead_code)] // API pública de SEO (Model B): retenida para el render público.
pub fn json_ld_for_series(series: &Series, site_url: &str) -> String {
    let canonical = canonical_for(site_url, &format!("/{}/", series.slug));
    let obj = json!({
        "@context": "https://schema.org",
        "@type": "ItemList",
        "name": series.title,
        "description": series.description.clone().unwrap_or_default(),
        "url": canonical,
        "itemListElement": [],
    });
    json_ld_to_html_string(&obj)
}

/// SEO resuelto para plantillas: override > derivado.
#[derive(Debug, Clone)]
#[allow(dead_code)] // API pública de SEO (Model B): retenida para el render público.
pub struct ResolvedSeo {
    pub page_title: String,       // <title>
    pub meta_description: String, // <meta name="description">
    pub canonical: String,        // <link rel="canonical">
    pub og_title: String,         // og:title / twitter:title
    pub og_description: String,   // og:description / twitter:description
    pub og_image: Option<String>, // og:image / twitter:image (URL absoluta)
    pub og_type: &'static str,    // og:type
    pub robots_noindex: bool,     // <meta name="robots" content="noindex, nofollow">
    pub json_ld: String,          // JSON-LD (ya generado por funciones existentes)
    /// Reservado para futuras integraciones (p. ej. SEO scoring, análisis semántico).
    #[allow(dead_code)]
    pub focus_keyword: Option<String>,
}

/// Configuración de sitio para derivar valores por defecto.
#[derive(Debug, Clone)]
#[allow(dead_code)] // API pública de SEO (Model B): retenida para el render público.
pub struct SiteSeoConfig {
    pub site_url: String,
    #[allow(dead_code)]
    pub site_title: String,
    pub site_description: String,
}

/// Resuelve los valores SEO para un episodio aplicando precedencia:
/// override (campos del episodio/serie) > derivado (config sitio + episodio/serie).
#[allow(dead_code)] // API pública de SEO (Model B): retenida para el render público.
pub fn resolve_seo_episode(
    episode: &Episode,
    series: &Series,
    path: &str,
    config: &SiteSeoConfig,
    featured_media_url: Option<String>,
    json_ld: String,
) -> ResolvedSeo {
    // page_title: override meta_title > episode.title (la plantilla añade " - site_name")
    let page_title = episode
        .seo_title
        .clone()
        .unwrap_or_else(|| episode.title.clone());

    // meta_description: override meta_description > episode.excerpt > series.description > site_description
    let meta_description = episode
        .seo_description
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| episode.excerpt.clone().filter(|s| !s.trim().is_empty()))
        .or_else(|| series.description.clone().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| config.site_description.clone());

    // canonical: override canonical_url > canonical_for(site_url, path)
    let canonical = episode
        .canonical_url
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| canonical_for(&config.site_url, path));

    // og_title: override og_title > episode.title
    let og_title = episode
        .og_title
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| episode.title.clone());

    // og_description: override og_description > meta_description (ya resuelto)
    let og_description = episode
        .og_description
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| meta_description.clone());

    // og_image: override og_image (resuelto a URL) > featured_media_url
    let og_image = featured_media_url;

    // og_type: según series.r#type
    let og_type = match series.r#type {
        SeriesType::Post | SeriesType::Show => "article",
        SeriesType::Podcast => "music.song",
    };

    // robots_noindex: solo true si robots_noindex == 1
    let robots_noindex = episode.robots_noindex != 0;

    // focus_keyword: se pasa tal cual (reservado, no se usa en render)
    let focus_keyword = episode.focus_keyword.clone();

    ResolvedSeo {
        page_title,
        meta_description,
        canonical,
        og_title,
        og_description,
        og_image,
        og_type,
        robots_noindex,
        json_ld,
        focus_keyword,
    }
}

/// Resuelve los valores SEO para una página aplicando precedencia:
/// override (campos de la página) > derivado (config sitio + página).
#[allow(dead_code)] // API pública de SEO (Model B): retenida para el render público.
pub fn resolve_seo_page(
    page: &Page,
    path: &str,
    config: &SiteSeoConfig,
    featured_media_url: Option<String>,
    json_ld: String,
) -> ResolvedSeo {
    // page_title: override meta_title > page.title
    let page_title = page.seo_title.clone().unwrap_or_else(|| page.title.clone());

    // meta_description: override meta_description > page.seo_description > site_description
    let meta_description = page
        .seo_description
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| config.site_description.clone());

    // canonical: override canonical_url > canonical_for(site_url, path)
    let canonical = page
        .canonical_url
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| canonical_for(&config.site_url, path));

    // og_title: override og_title > page.title
    let og_title = page
        .og_title
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| page.title.clone());

    // og_description: override og_description > meta_description
    let og_description = page
        .og_description
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| meta_description.clone());

    // og_image: override og_image > featured_media_url
    let og_image = featured_media_url;

    // og_type: website para páginas
    let og_type = "website";

    // robots_noindex: solo true si robots_noindex == 1
    let robots_noindex = page.robots_noindex != 0;

    // focus_keyword: reservado
    let focus_keyword = page.focus_keyword.clone();

    ResolvedSeo {
        page_title,
        meta_description,
        canonical,
        og_title,
        og_description,
        og_image,
        og_type,
        robots_noindex,
        json_ld,
        focus_keyword,
    }
}

/// Resuelve los valores SEO para una landing de serie.
#[allow(dead_code)] // API pública de SEO (Model B): retenida para el render público.
pub fn resolve_seo_series(
    series: &Series,
    path: &str,
    config: &SiteSeoConfig,
    featured_media_url: Option<String>,
    json_ld: String,
) -> ResolvedSeo {
    let page_title = series
        .seo_title
        .clone()
        .unwrap_or_else(|| series.title.clone());

    // meta_description: override meta_description > series.description > site_description
    let meta_description = series
        .seo_description
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| series.description.clone().filter(|s| !s.trim().is_empty()))
        .unwrap_or_else(|| config.site_description.clone());

    let canonical = series
        .canonical_url
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| canonical_for(&config.site_url, path));

    let og_title = series
        .og_title
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| series.title.clone());

    let og_description = series
        .og_description
        .clone()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| meta_description.clone());

    let og_image = featured_media_url;
    let og_type = "website";
    let robots_noindex = series.robots_noindex != 0;
    let focus_keyword = series.focus_keyword.clone();

    ResolvedSeo {
        page_title,
        meta_description,
        canonical,
        og_title,
        og_description,
        og_image,
        og_type,
        robots_noindex,
        json_ld,
        focus_keyword,
    }
}

/// Obtiene la URL absoluta de la imagen OG desde og_image_id.
#[allow(dead_code)] // API pública de SEO (Model B): retenida para el render público.
pub async fn fetch_og_image_url(
    pool: &sqlx::SqlitePool,
    site_url: &str,
    og_image_id: Option<&str>,
) -> Option<String> {
    if let Some(id) = og_image_id {
        let row = sqlx::query("SELECT filename FROM media_files WHERE id = ?")
            .bind(id)
            .fetch_optional(pool)
            .await
            .ok()?;
        row.and_then(|r| r.try_get::<String, _>("filename").ok())
            .map(|filename| absolute_url(site_url, &format!("/media/{filename}")))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::episode::{Episode, EpisodeStatus};
    use crate::models::meta::AudioMeta;
    use crate::models::meta::EpisodeMeta;
    use crate::models::page::{Page, PageStatus};
    use crate::models::series::{Series, SeriesStatus, SeriesType};
    use chrono::DateTime;

    fn sample_series(kind: SeriesType) -> Series {
        Series {
            id: 1,
            slug: "mi-serie".to_string(),
            r#type: kind,
            title: "Mi Serie".to_string(),
            description: Some("Descripción de la serie".to_string()),
            description_html: None,
            intro_content_md: None,
            intro_content_html: None,
            cover_image: None,
            seo_title: None,
            seo_description: None,
            seo_json_ld: None,
            canonical_url: None,
            og_title: None,
            og_description: None,
            robots_noindex: 0,
            focus_keyword: None,
            allow_comments_on_intro: false,
            default_season: 1,
            sort_order: 0,
            status: SeriesStatus::Published,
            created_at: "2026-01-01 00:00:00".to_string(),
            updated_at: "2026-01-01 00:00:00".to_string(),
            template: "series.html".to_string(),
            episode_template: None,
            episodes_count: None,
            last_episode_at: None,
        }
    }

    fn sample_episode() -> Episode {
        Episode {
            id: 10,
            series_id: Some(1),
            number: 3,
            season: 1,
            slug: "hola-mundo".to_string(),
            title: "Hola Mundo".to_string(),
            content_md: "# Hola".to_string(),
            content_html: "<h1>Hola</h1>".to_string(),
            excerpt: Some("Resumen del episodio".to_string()),
            seo_title: None,
            seo_description: None,
            seo_json_ld: None,
            canonical_url: None,
            og_title: None,
            og_description: None,
            robots_noindex: 0,
            focus_keyword: None,
            status: EpisodeStatus::Published,
            published_at: Some(
                DateTime::parse_from_rfc3339("2026-01-02T03:04:05Z")
                    .unwrap()
                    .with_timezone(&chrono::Utc),
            ),
            scheduled_at: None,
            meta: EpisodeMeta::default(),
            sort_order: 0,
            created_at: "2026-01-01 00:00:00".to_string(),
            updated_at: "2026-01-01 00:00:00".to_string(),
            template: None,
            featured_image_url: None,
        }
    }

    fn sample_page() -> Page {
        Page {
            id: 20,
            slug: "acerca-de".to_string(),
            title: "Acerca de".to_string(),
            content_md: "# Acerca de".to_string(),
            content_html: "<h1>Acerca de</h1>".to_string(),
            seo_title: None,
            seo_description: Some("Página acerca de".to_string()),
            seo_json_ld: None,
            status: PageStatus::Published,
            template: "page.html".to_string(),
            created_at: DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&chrono::Utc),
            updated_at: DateTime::parse_from_rfc3339("2026-01-01T00:00:00Z")
                .unwrap()
                .with_timezone(&chrono::Utc),
            canonical_url: None,
            og_title: None,
            og_description: None,
            robots_noindex: 0,
            focus_keyword: None,
        }
    }

    fn site_config() -> SiteSeoConfig {
        SiteSeoConfig {
            site_url: "https://example.com".into(),
            site_title: "Mi Sitio".into(),
            site_description: "Descripción del sitio".into(),
        }
    }

    #[test]
    fn canonical_is_absolute_and_trailing_slashed() {
        let c = canonical_for("https://example.com/", "/post/hola/");
        assert_eq!(c, "https://example.com/post/hola/");
        let c2 = canonical_for("https://example.com", "post/hola");
        assert_eq!(c2, "https://example.com/post/hola/");
    }

    #[test]
    fn json_ld_episode_post_is_blog_posting() {
        let s = sample_series(SeriesType::Post);
        let e = sample_episode();
        let ld = json_ld_for_episode(&s, &e);
        let v: Value = serde_json::from_str(&ld).expect("JSON válido");
        assert_eq!(v["@type"], "BlogPosting");
        assert_eq!(v["@context"], "https://schema.org");
        assert_eq!(v["url"], "/mi-serie/hola-mundo/");
    }

    #[test]
    fn json_ld_episode_podcast_is_podcast_episode() {
        let s = sample_series(SeriesType::Podcast);
        let mut e = sample_episode();
        e.meta.audio = Some(AudioMeta {
            url: "https://cdn.example/ep.mp3".to_string(),
            duration: Some(120),
            guid: None,
            size_bytes: None,
            mime: Some("audio/mpeg".to_string()),
        });
        let ld = json_ld_for_episode(&s, &e);
        let v: Value = serde_json::from_str(&ld).expect("JSON válido");
        assert_eq!(v["@type"], "PodcastEpisode");
        assert_eq!(v["associatedMedia"]["@type"], "AudioObject");
        assert_eq!(
            v["associatedMedia"]["contentUrl"],
            "https://cdn.example/ep.mp3"
        );
    }

    #[test]
    fn json_ld_episode_show_is_video_object() {
        let s = sample_series(SeriesType::Show);
        let e = sample_episode();
        let ld = json_ld_for_episode(&s, &e);
        let v: Value = serde_json::from_str(&ld).expect("JSON válido");
        assert_eq!(v["@type"], "VideoObject");
    }

    #[test]
    fn json_ld_page_is_web_page() {
        let p = sample_page();
        let ld = json_ld_for_page(&p, "https://example.com");
        let v: Value = serde_json::from_str(&ld).expect("JSON válido");
        assert_eq!(v["@type"], "WebPage");
        assert_eq!(v["url"], "https://example.com/acerca-de/");
    }

    #[test]
    fn json_ld_series_is_item_list() {
        let s = sample_series(SeriesType::Post);
        let ld = json_ld_for_series(&s, "https://example.com");
        let v: Value = serde_json::from_str(&ld).expect("JSON válido");
        assert_eq!(v["@type"], "ItemList");
        assert_eq!(v["name"], "Mi Serie");
    }

    #[test]
    fn resolve_seo_episode_uses_derived_when_no_overrides() {
        let e = sample_episode();
        let s = sample_series(SeriesType::Post);
        let config = site_config();
        let json_ld = "{}".to_string();

        let resolved = resolve_seo_episode(&e, &s, "/mi-serie/hola-mundo/", &config, None, json_ld);

        assert_eq!(resolved.page_title, "Hola Mundo");
        assert_eq!(resolved.meta_description, "Resumen del episodio");
        assert_eq!(
            resolved.canonical,
            "https://example.com/mi-serie/hola-mundo/"
        );
        assert_eq!(resolved.og_title, "Hola Mundo");
        assert_eq!(resolved.og_description, "Resumen del episodio");
        assert_eq!(resolved.og_image, None);
        assert!(!resolved.robots_noindex);
        assert_eq!(resolved.og_type, "article");
    }

    #[test]
    fn resolve_seo_episode_uses_overrides_when_present() {
        let mut e = sample_episode();
        e.seo_title = Some("Custom Title".into());
        e.seo_description = Some("Custom description".into());
        e.canonical_url = Some("https://custom.com/canonical/".into());
        e.og_title = Some("Custom OG Title".into());
        e.og_description = Some("Custom OG desc".into());
        e.robots_noindex = 1;

        let s = sample_series(SeriesType::Post);
        let config = site_config();
        let json_ld = "{}".to_string();

        let resolved = resolve_seo_episode(&e, &s, "/mi-serie/hola-mundo/", &config, None, json_ld);

        assert_eq!(resolved.page_title, "Custom Title");
        assert_eq!(resolved.meta_description, "Custom description");
        assert_eq!(resolved.canonical, "https://custom.com/canonical/");
        assert_eq!(resolved.og_title, "Custom OG Title");
        assert_eq!(resolved.og_description, "Custom OG desc");
        assert!(resolved.robots_noindex);
    }

    #[test]
    fn resolve_seo_page_uses_derived_when_no_overrides() {
        let p = sample_page();
        let config = site_config();
        let json_ld = "{}".to_string();

        let resolved = resolve_seo_page(&p, "/acerca-de/", &config, None, json_ld);

        assert_eq!(resolved.page_title, "Acerca de");
        assert_eq!(resolved.meta_description, "Página acerca de");
        assert_eq!(resolved.canonical, "https://example.com/acerca-de/");
        assert_eq!(resolved.og_title, "Acerca de");
        assert_eq!(resolved.og_description, "Página acerca de");
        assert_eq!(resolved.og_image, None);
        assert!(!resolved.robots_noindex);
        assert_eq!(resolved.og_type, "website");
    }

    #[test]
    fn resolve_seo_series_uses_derived_when_no_overrides() {
        let s = sample_series(SeriesType::Post);
        let config = site_config();
        let json_ld = "{}".to_string();

        let resolved = resolve_seo_series(&s, "/mi-serie/", &config, None, json_ld);

        assert_eq!(resolved.page_title, "Mi Serie");
        assert_eq!(resolved.meta_description, "Descripción de la serie");
        assert_eq!(resolved.canonical, "https://example.com/mi-serie/");
        assert_eq!(resolved.og_title, "Mi Serie");
        assert_eq!(resolved.og_description, "Descripción de la serie");
        assert_eq!(resolved.og_image, None);
        assert!(!resolved.robots_noindex);
        assert_eq!(resolved.og_type, "website");
    }

    #[test]
    fn resolve_seo_series_meta_description_falls_back_to_site_when_empty() {
        let mut s = sample_series(SeriesType::Post);
        s.description = Some("   ".into());
        let config = site_config();
        let json_ld = "{}".to_string();

        let resolved = resolve_seo_series(&s, "/mi-serie/", &config, None, json_ld);

        assert_eq!(resolved.meta_description, "Descripción del sitio");
    }

    #[test]
    fn resolve_seo_series_seo_description_overrides_series_description() {
        let mut s = sample_series(SeriesType::Post);
        s.seo_description = Some("SEO de la serie".into());
        let config = site_config();
        let json_ld = "{}".to_string();

        let resolved = resolve_seo_series(&s, "/mi-serie/", &config, None, json_ld);

        assert_eq!(resolved.meta_description, "SEO de la serie");
    }

    #[test]
    fn compose_title_default_template() {
        assert_eq!(
            compose_title("{page_title} - {site_name}", "Hola", "Sitio"),
            "Hola - Sitio"
        );
    }

    #[test]
    fn compose_title_empty_page_title_returns_site_name_only() {
        assert_eq!(
            compose_title("{page_title} - {site_name}", "", "Sitio"),
            "Sitio"
        );
        assert_eq!(
            compose_title("{page_title} - {site_name}", "   ", "Sitio"),
            "Sitio"
        );
    }

    #[test]
    fn compose_title_custom_template() {
        assert_eq!(
            compose_title("{site_name} | {page_title}", "Hola", "Sitio"),
            "Sitio | Hola"
        );
    }

    #[test]
    fn compose_title_invalid_template_falls_back_to_default() {
        for tpl in [
            "",
            "   ",
            "Solo titulo",
            "{page_title} sin sitio",
            "{site_name} sin pagina",
            "{page_title} - {site_name}\ninyectado",
            "{page_title} - {site_name}\rinyeccion",
        ] {
            assert_eq!(
                compose_title(tpl, "Hola", "Sitio"),
                "Hola - Sitio",
                "plantilla inválida: {tpl:?}"
            );
        }
    }

    #[test]
    fn compose_title_trims_template_spaces() {
        assert_eq!(
            compose_title("  {page_title} - {site_name}  ", "Hola", "Sitio"),
            "Hola - Sitio"
        );
    }

    #[test]
    fn verification_token_validation_is_conservative() {
        assert!(is_valid_verification_token("abc-123_XYZ"));
        assert!(!is_valid_verification_token(""));
        assert!(!is_valid_verification_token("con espacios"));
        assert!(!is_valid_verification_token("<script>"));
        assert!(!is_valid_verification_token("a\"b"));
        assert!(!is_valid_verification_token("a'b"));
        assert!(!is_valid_verification_token("a\tb"));
        assert!(!is_valid_verification_token("a\nb"));
    }

    #[test]
    fn umami_script_url_validation_requires_http_https() {
        assert!(is_valid_umami_script_url("https://umami.example/script.js"));
        assert!(is_valid_umami_script_url("http://localhost:3000/script.js"));
        assert!(!is_valid_umami_script_url(""));
        assert!(!is_valid_umami_script_url("javascript:alert(1)"));
        assert!(!is_valid_umami_script_url("ftp://example.com/script.js"));
        assert!(!is_valid_umami_script_url("no-es-url"));
        assert!(!is_valid_umami_script_url("https://exa mple.com/script.js"));
    }
}
