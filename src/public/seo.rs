//! SEO on-page y JSON-LD tipado por `post_type`.
//! Los valores de sitio/autor se fundamentan en `settings.general.*`.

use serde_json::{json, Value};

use crate::content::models::Post;

use super::db::{PodcastEpisodeRow, SoftwareProfileRow};

/// Serializa JSON-LD y lo hace seguro para incrustar dentro de
/// `<script type="application/ld+json">...</script>`.
///
/// `serde_json` no escapa `<`, `>` ni `&`, por lo que un valor como
/// `</script><script>...` rompería el contexto del script y permitiría XSS.
/// Escapamos esos bytes (y los separadores de línea Unicode U+2028/U+2029)
/// a secuencias `\uXXXX`, que son JSON válido y no pueden cerrar la etiqueta.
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

fn author_value(author_name: &str) -> Value {
    let name = if author_name.trim().is_empty() {
        "Autor"
    } else {
        author_name.trim()
    };
    json!({"@type": "Person", "name": name})
}

fn base_doc(
    post: &Post,
    site_url: &str,
    author_name: &str,
    canonical: &str,
    type_name: &str,
    name_field: &str,
) -> Value {
    let mut doc = json!({
        "@context": "https://schema.org",
        "@type": type_name,
        "url": canonical,
        "author": author_value(author_name),
    });
    doc[name_field] = Value::String(post.title.clone());
    if let Some(date) = post.published_at.as_ref().or(Some(&post.created_at)) {
        doc["datePublished"] = Value::String(date.clone());
    }
    if let Some(summary) = post.summary.as_ref().filter(|s| !s.trim().is_empty()) {
        doc["description"] = Value::String(summary.clone());
    }
    // mainEntityOfPage ayuda a los validadores; URL absoluta.
    doc["mainEntityOfPage"] = json!({"@type": "WebPage", "@id": canonical});
    let _ = site_url; // site_url ya materializado en canonical
    doc
}

pub fn json_ld_for_post(
    post: &Post,
    site_url: &str,
    author_name: &str,
    canonical: &str,
    image_url: Option<&str>,
) -> String {
    let (type_name, name_field, og_type) = match post.post_type.as_str() {
        "post" => ("Article", "headline", "article"),
        "page" => ("WebPage", "name", "website"),
        "note" => ("NotePage", "name", "article"),
        "tutorial" => ("HowTo", "name", "article"),
        "chapter" => ("Chapter", "name", "article"),
        "podcast" => ("PodcastEpisode", "name", "music.song"),
        "software" => ("SoftwareApplication", "name", "website"),
        _ => ("WebPage", "name", "website"),
    };
    let mut doc = base_doc(
        post,
        site_url,
        author_name,
        canonical,
        type_name,
        name_field,
    );
    if let Some(image) = image_url {
        doc["image"] = Value::String(image.to_string());
    }
    let _ = og_type;
    json_ld_to_html_string(&doc)
}

pub fn json_ld_for_podcast(
    post: &Post,
    episode: Option<&PodcastEpisodeRow>,
    site_url: &str,
    author_name: &str,
    canonical: &str,
) -> String {
    let mut doc = base_doc(
        post,
        site_url,
        author_name,
        canonical,
        "PodcastEpisode",
        "name",
    );
    if let Some(ep) = episode {
        doc["associatedMedia"] = json!({
            "@type": "MediaObject",
            "contentUrl": ep.audio_url,
            "encodingFormat": ep.audio_type,
        });
        if ep.duration_seconds > 0 {
            doc["duration"] = Value::String(format!("PT{}S", ep.duration_seconds));
        }
        if let Some(n) = ep.episode_number {
            doc["episodeNumber"] = json!(n);
        }
        if let Some(s) = ep.season_number {
            doc["partOfSeason"] = json!({"@type": "PodcastSeason", "seasonNumber": s});
        }
    }
    json_ld_to_html_string(&doc)
}

pub fn json_ld_for_software(
    post: &Post,
    profile: Option<&SoftwareProfileRow>,
    site_url: &str,
    author_name: &str,
    canonical: &str,
) -> String {
    let mut doc = base_doc(
        post,
        site_url,
        author_name,
        canonical,
        "SoftwareApplication",
        "name",
    );
    if let Some(sw) = profile {
        doc["softwareVersion"] = Value::String(sw.version.clone());
        if let Some(lic) = sw.license.as_ref() {
            doc["license"] = Value::String(lic.clone());
        }
        if let Some(repo) = sw.repository_url.as_ref() {
            doc["codeRepository"] = Value::String(repo.clone());
        }
        if let Some(dl) = sw.download_url.as_ref() {
            doc["downloadUrl"] = Value::String(dl.clone());
        }
        doc["operatingSystem"] = Value::String(sw.platform.clone());
    }
    json_ld_to_html_string(&doc)
}

pub fn json_ld_for_tutorial_index(
    tutorial: &Post,
    chapters: &[Post],
    site_url: &str,
    author_name: &str,
    canonical: &str,
) -> String {
    let mut howto = base_doc(tutorial, site_url, author_name, canonical, "HowTo", "name");
    let steps: Vec<Value> = chapters
        .iter()
        .map(|ch| {
            let ch_url = canonical_for(
                site_url,
                &format!("/tutorial/{}/{}/", tutorial.slug, ch.slug),
            );
            json!({
                "@type": "HowToStep",
                "name": ch.title,
                "url": ch_url,
                "position": ch.chapter_order,
            })
        })
        .collect();
    if !steps.is_empty() {
        howto["step"] = Value::Array(steps);
    }

    let chapter_nodes: Vec<Value> = chapters
        .iter()
        .map(|ch| {
            let ch_url = canonical_for(
                site_url,
                &format!("/tutorial/{}/{}/", tutorial.slug, ch.slug),
            );
            let mut node = base_doc(ch, site_url, author_name, &ch_url, "Chapter", "name");
            node["isPartOf"] = json!({"@type": "HowTo", "name": tutorial.title, "url": canonical});
            node
        })
        .collect();

    // @graph contiene HowTo + Chapter (satisface "HowTo and Chapter is present").
    let mut graph = vec![howto];
    graph.extend(chapter_nodes);
    let doc = json!({
        "@context": "https://schema.org",
        "@graph": graph,
    });
    json_ld_to_html_string(&doc)
}

pub fn json_ld_for_chapter(
    chapter: &Post,
    tutorial: &Post,
    site_url: &str,
    author_name: &str,
    canonical: &str,
) -> String {
    let mut doc = base_doc(chapter, site_url, author_name, canonical, "Chapter", "name");
    let tutorial_url = canonical_for(site_url, &format!("/tutorial/{}/", tutorial.slug));
    doc["isPartOf"] = json!({"@type": "HowTo", "name": tutorial.title, "url": tutorial_url});
    doc["position"] = json!(chapter.chapter_order);
    json_ld_to_html_string(&doc)
}

pub fn post_og_type(post_type: &str) -> &'static str {
    match post_type {
        "post" | "note" | "tutorial" | "chapter" => "article",
        "podcast" => "music.song",
        _ => "website",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::models::Post;

    fn sample_post(post_type: &str) -> Post {
        Post {
            id: "01TEST".into(),
            slug: "hola".into(),
            post_type: post_type.into(),
            title: "Hola".into(),
            summary: Some("Resumen".into()),
            content_md: "md".into(),
            content_html: "<p>md</p>".into(),
            status: "published".into(),
            visibility: "public".into(),
            password_hash: None,
            published_at: Some("2026-01-02 03:04:05".into()),
            created_at: "2026-01-01 00:00:00".into(),
            updated_at: "2026-01-01 00:00:00".into(),
            tutorial_id: None,
            featured_media_id: None,
            external_id: None,
            chapter_order: 0,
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
    fn json_ld_post_is_article_with_required_fields() {
        let post = sample_post("post");
        let ld = json_ld_for_post(
            &post,
            "https://example.com",
            "Lorenzo",
            "https://example.com/post/hola/",
            None,
        );
        let v: Value = serde_json::from_str(&ld).expect("JSON válido");
        assert_eq!(v["@type"], "Article");
        assert_eq!(v["headline"], "Hola");
        assert_eq!(v["url"], "https://example.com/post/hola/");
        assert_eq!(v["author"]["name"], "Lorenzo");
        assert!(v.get("datePublished").is_some());
    }

    #[test]
    fn json_ld_type_mapping_covers_all_post_types() {
        let cases = [
            ("post", "Article"),
            ("page", "WebPage"),
            ("note", "NotePage"),
            ("tutorial", "HowTo"),
            ("chapter", "Chapter"),
            ("podcast", "PodcastEpisode"),
            ("software", "SoftwareApplication"),
        ];
        for (pt, expected) in cases {
            let post = sample_post(pt);
            let ld = json_ld_for_post(
                &post,
                "https://example.com",
                "A",
                "https://example.com/x/",
                None,
            );
            let v: Value = serde_json::from_str(&ld).unwrap();
            assert_eq!(v["@type"], expected, "tipo para {pt}");
        }
    }

    #[test]
    fn json_ld_podcast_includes_media() {
        let post = sample_post("podcast");
        let ep = PodcastEpisodeRow {
            audio_url: "https://cdn/ep.mp3".into(),
            audio_type: "audio/mpeg".into(),
            duration_seconds: 120,
            episode_number: Some(1),
            season_number: Some(2),
            episode_type: "full".into(),
            explicit: false,
            guid: Some("g".into()),
        };
        let ld = json_ld_for_podcast(
            &post,
            Some(&ep),
            "https://example.com",
            "Lorenzo",
            "https://example.com/podcast/hola/",
        );
        let v: Value = serde_json::from_str(&ld).unwrap();
        assert_eq!(v["@type"], "PodcastEpisode");
        assert_eq!(v["associatedMedia"]["contentUrl"], "https://cdn/ep.mp3");
        assert_eq!(v["author"]["name"], "Lorenzo");
    }

    #[test]
    fn json_ld_software_includes_version() {
        let post = sample_post("software");
        let sw = SoftwareProfileRow {
            version: "1.0.0".into(),
            license: Some("MIT".into()),
            repository_url: Some("https://repo".into()),
            download_url: None,
            platform: "linux".into(),
            architecture: "x86_64".into(),
        };
        let ld = json_ld_for_software(
            &post,
            Some(&sw),
            "https://example.com",
            "Lorenzo",
            "https://example.com/software/hola/",
        );
        let v: Value = serde_json::from_str(&ld).unwrap();
        assert_eq!(v["@type"], "SoftwareApplication");
        assert_eq!(v["softwareVersion"], "1.0.0");
        assert_eq!(v["codeRepository"], "https://repo");
    }

    #[test]
    fn json_ld_tutorial_index_contains_howto_and_chapters() {
        let tutorial = sample_post("tutorial");
        let mut ch = sample_post("chapter");
        ch.slug = "cap-1".into();
        ch.title = "Cap 1".into();
        ch.chapter_order = 1;
        let ld = json_ld_for_tutorial_index(
            &tutorial,
            &[ch],
            "https://example.com",
            "Lorenzo",
            "https://example.com/tutorial/hola/",
        );
        let v: Value = serde_json::from_str(&ld).unwrap();
        let graph = v["@graph"].as_array().expect("graph");
        assert!(graph.iter().any(|n| n["@type"] == "HowTo"));
        assert!(graph.iter().any(|n| n["@type"] == "Chapter"));
    }
}
