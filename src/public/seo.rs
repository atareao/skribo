//! SEO on-page y JSON-LD tipado por `post_type`.
//! Los valores de sitio/autor se fundamentan en `settings.general.*`.

use serde_json::{json, Value};

use crate::content::models::Post;

use super::db::{PodcastEpisodeRow, SoftwareProfileRow};

pub fn absolute_url(site_url: &str, path: &str) -> String {
    let base = site_url.trim_end_matches('/');
    let p = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    format!("{base}{p}")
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

pub fn json_ld_for_post(post: &Post, site_url: &str, author_name: &str, canonical: &str) -> String {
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
    let doc = base_doc(
        post,
        site_url,
        author_name,
        canonical,
        type_name,
        name_field,
    );
    let _ = og_type;
    serde_json::to_string(&doc).unwrap_or_else(|_| "{}".to_string())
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
    serde_json::to_string(&doc).unwrap_or_else(|_| "{}".to_string())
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
    serde_json::to_string(&doc).unwrap_or_else(|_| "{}".to_string())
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
    serde_json::to_string(&doc).unwrap_or_else(|_| "{}".to_string())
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
    serde_json::to_string(&doc).unwrap_or_else(|_| "{}".to_string())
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
            let ld = json_ld_for_post(&post, "https://example.com", "A", "https://example.com/x/");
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
