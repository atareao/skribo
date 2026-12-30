//! Generación de JSON-LD para episodios (schema.org).
//! Módulo plano (convención del repo: junto a css.rs, media.rs, markdown.rs).
//! Desviación deliberada respecto al plan: NO `src/utils/json_ld.rs`.

use serde_json::{json, Value};

use crate::models::episode::Episode;
use crate::models::series::{Series, SeriesType};
use crate::public::urls::episode_public_url;

/// Genera JSON-LD para un episodio según el tipo de serie.
/// Match total sobre `SeriesType` (post/podcast/show) — sin fallback silencioso.
#[allow(clippy::let_and_return)]
pub fn generate_json_ld(series: &Series, episode: &Episode) -> String {
    let url = episode_public_url(&series.slug, &episode.slug, episode.number);

    let obj = match series.r#type {
        SeriesType::Post => json!({
            "@context": "https://schema.org",
            "@type": "BlogPosting",
            "headline": episode.title,
            "name": episode.title,
            "url": url,
            "datePublished": episode.published_at.map(|dt| dt.to_rfc3339()),
            "dateModified": episode.updated_at,
        }),
        SeriesType::Podcast => {
            let mut v = json!({
                "@context": "https://schema.org",
                "@type": "PodcastEpisode",
                "name": episode.title,
                "url": url,
                "datePublished": episode.published_at.map(|dt| dt.to_rfc3339()),
                "episodeNumber": episode.number,
            });
            if episode.season > 0 {
                v["partOfSeason"] = json!({
                    "@type": "PodcastSeason",
                    "seasonNumber": episode.season,
                });
            }
            if let Some(audio) = &episode.meta.audio {
                let mut media = json!({
                    "@type": "AudioObject",
                    "contentUrl": audio.url,
                });
                if let Some(mime) = &audio.mime {
                    media["encodingFormat"] = Value::String(mime.clone());
                }
                if let Some(dur) = audio.duration {
                    media["duration"] = Value::String(format!("PT{}S", dur));
                }
                v["associatedMedia"] = media;
            }
            if let Some(desc) = &episode.excerpt {
                if !desc.trim().is_empty() {
                    v["description"] = Value::String(desc.clone());
                }
            }
            v
        }
        SeriesType::Show => {
            let mut v = json!({
                "@context": "https://schema.org",
                "@type": "VideoObject",
                "name": episode.title,
                "url": url,
                "uploadDate": episode.published_at.map(|dt| dt.to_rfc3339()),
            });
            if let Some(desc) = &episode.excerpt {
                if !desc.trim().is_empty() {
                    v["description"] = Value::String(desc.clone());
                }
            }
            v
        }
    };

    // Safety: prevent </script> breakout from JSON embedded in HTML <script> block
    sanitize_json_ld(&serde_json::to_string(&obj).unwrap_or_else(|_| "{}".to_string()))
}

/// Escapa los caracteres peligrosos `</script>` y `<script>` que pueden
// provocar XSS almacenado cuando se insertan valores `seo_json_ld` o
// `seo_title` procedentes de la BD/panel admin en el contexto de la plantilla.
// La plantilla los aplica `safe` (raw HTML), por lo que deben estar
// escapados aquí en lugar de confiar en el autoescape de MiniJinja.
pub fn sanitize_json_ld(raw: &str) -> String {
    raw.replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::episode::{Episode, EpisodeStatus};
    use crate::models::meta::{AudioMeta, EpisodeMeta};
    use crate::models::series::{Series, SeriesStatus, SeriesType};

    fn sample_series(kind: SeriesType) -> Series {
        Series {
            id: 1,
            slug: "mi-serie".to_string(),
            r#type: kind,
            title: "Mi Serie".to_string(),
            description: None,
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
            excerpt: Some("Resumen".to_string()),
            seo_title: None,
            seo_description: None,
            seo_json_ld: None,
            canonical_url: None,
            og_title: None,
            og_description: None,
            robots_noindex: 0,
            focus_keyword: None,
            status: EpisodeStatus::Published,
            published_at: None,
            scheduled_at: None,
            meta: EpisodeMeta::default(),
            sort_order: 0,
            created_at: "2026-01-01 00:00:00".to_string(),
            updated_at: "2026-01-01 00:00:00".to_string(),
            template: None,
            featured_image_url: None,
        }
    }

    #[test]
    fn json_ld_post_is_blog_posting() {
        let s = sample_series(SeriesType::Post);
        let e = sample_episode();
        let out = generate_json_ld(&s, &e);
        let v: serde_json::Value = serde_json::from_str(&out).expect("valid json");
        assert_eq!(v["@type"], "BlogPosting");
        assert_eq!(v["@context"], "https://schema.org");
        assert_eq!(v["url"], "/mi-serie/hola-mundo/");
    }

    #[test]
    fn json_ld_podcast_is_podcast_episode() {
        let s = sample_series(SeriesType::Podcast);
        let mut e = sample_episode();
        e.meta.audio = Some(AudioMeta {
            url: "https://cdn.example/ep.mp3".to_string(),
            duration: Some(120),
            guid: None,
            size_bytes: None,
            mime: Some("audio/mpeg".to_string()),
        });
        let out = generate_json_ld(&s, &e);
        let v: serde_json::Value = serde_json::from_str(&out).expect("valid json");
        assert_eq!(v["@type"], "PodcastEpisode");
        assert_eq!(v["associatedMedia"]["@type"], "AudioObject");
        assert_eq!(
            v["associatedMedia"]["contentUrl"],
            "https://cdn.example/ep.mp3"
        );
    }

    #[test]
    fn json_ld_show_is_video_object() {
        let s = sample_series(SeriesType::Show);
        let e = sample_episode();
        let out = generate_json_ld(&s, &e);
        let v: serde_json::Value = serde_json::from_str(&out).expect("valid json");
        assert_eq!(v["@type"], "VideoObject");
    }

    #[test]
    fn json_ld_escapes_script_breakout() {
        let s = sample_series(SeriesType::Post);
        let mut e = sample_episode();
        e.title = "Hola </script><script>alert(1)</script>".to_string();
        let out = generate_json_ld(&s, &e);
        assert!(
            !out.contains("</script>"),
            "must not contain raw </script>: {out}"
        );
        assert!(
            !out.contains("<script>"),
            "must not contain raw <script>: {out}"
        );
        let v: serde_json::Value =
            serde_json::from_str(&out).expect("valid json even with tricky title");
        assert_eq!(v["@type"], "BlogPosting");
    }
}
