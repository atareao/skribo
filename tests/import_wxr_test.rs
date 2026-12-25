//! Tests de integración del parser WXR y del mapeo al Modelo B.
//!
//! RED (T1.1): expresan el comportamiento esperado tras `eliminate-model-a`
//! — los ítems WXR se mapean a series/episodios/páginas/media, no a `posts`.
//! Contra los stubs `todo!()` actuales estos tests fallan (panic), lo que es
//! el estado RED esperado antes de T1.2.

use std::collections::HashMap;
use std::path::PathBuf;

use skribo::import::wxr::{
    extract_youtube_video, mapped_status_to_episode_status, series_for_item,
};
use skribo::import::wxr::{map_podcast_episode_meta, map_show_episode_meta, map_status};
use skribo::import::wxr::{parse_wxr_bytes, parse_wxr_file, MappedStatus};
use skribo::import::{
    map_wxr_item_for_model_b, map_wxr_status_to_model_b, ImportTarget, WxrItem, WxrMeta,
};
use skribo::models::meta::VideoPlatform;
use skribo::models::{EpisodeStatus, SeriesType};

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal.wxr")
}

/// Constructor mínimo de un `WxrItem` con los campos nuevos del Modelo B.
fn item(post_id: &str, post_type: &str, slug: &str, status: &str) -> WxrItem {
    WxrItem {
        post_id: post_id.to_string(),
        post_type: post_type.to_string(),
        title: format!("Ítem {post_id}"),
        slug: slug.to_string(),
        content_html_raw: String::new(),
        status: status.to_string(),
        post_date: "2020-01-01 08:00:00".to_string(),
        link: format!("https://wp.example/{slug}/"),
        parent_id: None,
        menu_order: None,
        postmeta: Vec::new(),
        terms: Vec::new(),
        thumbnail_id: None,
        attachment_url: None,
        comments: Vec::new(),
    }
}

fn meta(key: &str, value: &str) -> WxrMeta {
    WxrMeta {
        key: key.to_string(),
        value: value.to_string(),
    }
}

fn empty_map() -> HashMap<String, String> {
    HashMap::new()
}

#[test]
fn parse_minimal_wxr_extracts_item_fields() {
    let items = parse_wxr_file(&fixture_path()).expect("debe parsear el fixture");
    assert_eq!(items.len(), 4, "2 posts + 1 página + 1 adjunto");

    let first = &items[0];
    assert_eq!(first.post_id, "101");
    assert_eq!(first.post_type, "post");
    assert_eq!(first.title, "Primer post");
    assert_eq!(first.slug, "primer-post");
    assert_eq!(first.status, "publish");
    assert_eq!(first.post_date, "2019-05-01 10:00:00");
    assert_eq!(first.link, "https://example.com/2019/05/primer-post/");
    assert_eq!(first.content_html_raw, "<p>Hola <strong>mundo</strong></p>");
    assert_eq!(first.thumbnail_id.as_deref(), Some("201"));
    assert_eq!(first.terms.len(), 2);
    assert_eq!(first.terms[0].taxonomy, "category");
    assert_eq!(first.terms[0].slug, "noticias");
    assert_eq!(first.terms[1].taxonomy, "post_tag");
    assert_eq!(first.terms[1].slug, "rust");

    // El segundo post ejercita el unescape de entidades en texto plano.
    let second = &items[1];
    assert_eq!(second.title, "Segundo post & más");
    assert_eq!(second.status, "draft");

    let page = &items[2];
    assert_eq!(page.post_type, "page");
    assert_eq!(page.slug, "pagina-ejemplo");

    let attachment = &items[3];
    assert_eq!(attachment.post_type, "attachment");
    assert_eq!(
        attachment.attachment_url.as_deref(),
        Some("https://example.com/wp-content/uploads/foto.jpg")
    );
}

#[test]
fn parse_wxr_captures_postmeta_parent_and_menu_order() {
    let xml = r#"<?xml version="1.0"?>
<rss xmlns:wp="http://wordpress.org/export/1.2/" xmlns:content="http://purl.org/rss/1.0/modules/content/">
  <channel>
    <item>
      <title>Capítulo 1</title>
      <wp:post_id>7</wp:post_id>
      <wp:post_type>chapter</wp:post_type>
      <wp:post_parent>100</wp:post_parent>
      <wp:menu_order>3</wp:menu_order>
      <wp:postmeta><wp:meta_key>youtube_url</wp:meta_key><wp:meta_value>https://youtu.be/abc123</wp:meta_value></wp:postmeta>
    </item>
  </channel>
</rss>"#;
    let items = parse_wxr_bytes(xml.as_bytes()).expect("no debe fallar");
    assert_eq!(items.len(), 1);
    let it = &items[0];
    assert_eq!(it.post_type, "chapter");
    assert_eq!(it.parent_id.as_deref(), Some("100"));
    assert_eq!(it.menu_order.as_deref(), Some("3"));
    assert_eq!(
        it.meta("youtube_url").as_deref(),
        Some("https://youtu.be/abc123")
    );
}

#[test]
fn parse_wxr_tolerates_missing_fields() {
    let xml = r#"<?xml version="1.0"?><rss xmlns:wp="http://wordpress.org/export/1.2/"><channel><item><title>Solo titulo</title><wp:post_id>7</wp:post_id></item></channel></rss>"#;
    let items = parse_wxr_bytes(xml.as_bytes()).expect("no debe fallar con campos ausentes");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Solo titulo");
    assert_eq!(items[0].post_id, "7");
    assert_eq!(items[0].slug, "");
    assert_eq!(items[0].status, "");
    assert!(items[0].terms.is_empty());
    assert!(items[0].postmeta.is_empty());
    assert_eq!(items[0].parent_id, None);
    assert_eq!(items[0].menu_order, None);
}

// ── Mapeo de ítem → destino Modelo B ────────────────────────────────────

#[test]
fn post_maps_to_blog_series_episode() {
    let it = item("101", "post", "un-post", "publish");
    match map_wxr_item_for_model_b(&it, &empty_map()) {
        ImportTarget::Episode {
            series_slug,
            series_type,
            ..
        } => {
            assert_eq!(series_slug, "blog");
            assert_eq!(series_type, SeriesType::Post);
        }
        other => panic!("post debe mapear a Episode de la serie blog, fue {other:?}"),
    }
}

#[test]
fn page_maps_to_pages_table() {
    let it = item("102", "page", "una-pagina", "publish");
    assert_eq!(
        map_wxr_item_for_model_b(&it, &empty_map()),
        ImportTarget::Page
    );
}

#[test]
fn attachment_maps_to_media() {
    let it = item("103", "attachment", "foto", "inherit");
    assert_eq!(
        map_wxr_item_for_model_b(&it, &empty_map()),
        ImportTarget::Media
    );
}

#[test]
fn podcast_cpt_maps_to_podcast_series() {
    let it = item("200", "podcast", "ep-1", "publish");
    match map_wxr_item_for_model_b(&it, &empty_map()) {
        ImportTarget::Episode {
            series_slug,
            series_type,
            ..
        } => {
            assert_eq!(series_slug, "podcast");
            assert_eq!(series_type, SeriesType::Podcast);
        }
        other => panic!("podcast debe mapear a Episode de la serie podcast, fue {other:?}"),
    }
}

#[test]
fn tutorial_maps_to_own_show_series() {
    let it = item("300", "tutorial", "mi-tutorial", "publish");
    match map_wxr_item_for_model_b(&it, &empty_map()) {
        ImportTarget::Episode {
            series_slug,
            series_type,
            ..
        } => {
            assert_eq!(
                series_slug, "mi-tutorial",
                "una serie por tutorial (slug=tutorial)"
            );
            assert_eq!(series_type, SeriesType::Show);
        }
        other => panic!("tutorial debe mapear a serie show propia, fue {other:?}"),
    }
}

#[test]
fn chapter_maps_to_show_episode() {
    let mut it = item("301", "chapter", "capitulo-1", "publish");
    it.parent_id = Some("300".to_string());
    it.menu_order = Some("2".to_string());
    match map_wxr_item_for_model_b(&it, &empty_map()) {
        ImportTarget::Episode { series_type, .. } => {
            assert_eq!(
                series_type,
                SeriesType::Show,
                "capítulos van a una serie show"
            );
        }
        other => panic!("chapter debe mapear a Episode show, fue {other:?}"),
    }
}

#[test]
fn software_and_aplicaciones_map_to_show_series() {
    let soft = item("400", "software", "una-app", "publish");
    match map_wxr_item_for_model_b(&soft, &empty_map()) {
        ImportTarget::Episode {
            series_slug,
            series_type,
            ..
        } => {
            assert_eq!(series_slug, "software");
            assert_eq!(series_type, SeriesType::Show);
        }
        other => panic!("software debe mapear a serie show, fue {other:?}"),
    }

    let app = item("401", "aplicaciones", "otra-app", "publish");
    match map_wxr_item_for_model_b(&app, &empty_map()) {
        ImportTarget::Episode {
            series_slug,
            series_type,
            ..
        } => {
            assert_eq!(series_slug, "aplicaciones");
            assert_eq!(series_type, SeriesType::Show);
        }
        other => panic!("aplicaciones debe mapear a serie show, fue {other:?}"),
    }
}

#[test]
fn unknown_cpt_maps_to_post_series_named_after_type() {
    let it = item("500", "portfolio", "un-proyecto", "publish");
    match map_wxr_item_for_model_b(&it, &empty_map()) {
        ImportTarget::Episode {
            series_slug,
            series_type,
            ..
        } => {
            assert_eq!(series_slug, "portfolio", "slug = wp:post_type");
            assert_eq!(series_type, SeriesType::Post);
        }
        other => panic!("CPT desconocido debe mapear a serie post, fue {other:?}"),
    }
}

#[test]
fn trash_autodraft_and_inherit_items_are_skipped() {
    for status in ["trash", "auto-draft", "inherit"] {
        let it = item("600", "post", "basura", status);
        match map_wxr_item_for_model_b(&it, &empty_map()) {
            ImportTarget::Skip { reason } => assert!(
                !reason.is_empty(),
                "el motivo de omisión no debe estar vacío para {status}"
            ),
            other => panic!("estado {status} debe omitirse, fue {other:?}"),
        }
    }
}

// ── Mapeo de estado WordPress → EpisodeStatus ───────────────────────────

#[test]
fn status_mapping_publish_draft_scheduled() {
    assert_eq!(
        map_wxr_status_to_model_b("publish").unwrap(),
        EpisodeStatus::Published
    );
    assert_eq!(
        map_wxr_status_to_model_b("draft").unwrap(),
        EpisodeStatus::Draft
    );
    assert_eq!(
        map_wxr_status_to_model_b("pending").unwrap(),
        EpisodeStatus::Draft
    );
    assert_eq!(
        map_wxr_status_to_model_b("future").unwrap(),
        EpisodeStatus::Scheduled
    );
    assert_eq!(
        map_wxr_status_to_model_b("private").unwrap(),
        EpisodeStatus::Scheduled
    );
    for skipped in ["trash", "auto-draft", "inherit"] {
        assert!(
            map_wxr_status_to_model_b(skipped).is_err(),
            "el estado {skipped} debe ser Err (omitido)"
        );
    }
}

#[test]
fn map_status_covers_model_b_and_converts_to_episode_status() {
    assert_eq!(map_status("publish"), MappedStatus::Published);
    assert_eq!(map_status("draft"), MappedStatus::Draft);
    assert_eq!(map_status("pending"), MappedStatus::Draft);
    assert_eq!(map_status("future"), MappedStatus::Scheduled);
    assert_eq!(map_status("private"), MappedStatus::Scheduled);
    assert_eq!(map_status("trash"), MappedStatus::Skip);
    assert_eq!(map_status("auto-draft"), MappedStatus::Skip);
    assert_eq!(map_status("inherit"), MappedStatus::Skip);
    assert_eq!(map_status(" Publish "), MappedStatus::Published);
    assert_eq!(map_status("TRASH"), MappedStatus::Skip);

    assert_eq!(
        mapped_status_to_episode_status(MappedStatus::Published),
        Some(EpisodeStatus::Published)
    );
    assert_eq!(
        mapped_status_to_episode_status(MappedStatus::Draft),
        Some(EpisodeStatus::Draft)
    );
    assert_eq!(
        mapped_status_to_episode_status(MappedStatus::Scheduled),
        Some(EpisodeStatus::Scheduled)
    );
    assert_eq!(mapped_status_to_episode_status(MappedStatus::Skip), None);
}

#[test]
fn series_for_item_returns_none_for_page_and_media() {
    let page = item("1", "page", "p", "publish");
    assert!(series_for_item(&page).is_none(), "page va a `pages`");
    let media = item("2", "attachment", "f", "inherit");
    assert!(
        series_for_item(&media).is_none(),
        "attachment va a `media_files`"
    );

    let post = item("3", "post", "un-post", "publish");
    let (slug, ty, _title) = series_for_item(&post).expect("post va a serie blog");
    assert_eq!(slug, "blog");
    assert_eq!(ty, SeriesType::Post);
}

// ── Extracción de vídeo YouTube ─────────────────────────────────────────

#[test]
fn extracts_youtube_from_watch_be_and_embed_urls() {
    for content in [
        r#"<p>Mira <a href="https://www.youtube.com/watch?v=dQw4w9WgXcQ">esto</a></p>"#,
        r#"<p><a href="https://youtu.be/dQw4w9WgXcQ">esto</a></p>"#,
        r#"<iframe src="https://www.youtube.com/embed/dQw4w9WgXcQ"></iframe>"#,
    ] {
        let video = extract_youtube_video(None, content)
            .unwrap_or_else(|| panic!("debe extraer vídeo de {content}"));
        assert_eq!(video.platform, VideoPlatform::Youtube);
        assert_eq!(video.embed_id.as_deref(), Some("dQw4w9WgXcQ"));
        assert!(
            video.url.contains("dQw4w9WgXcQ"),
            "la url debe apuntar al vídeo: {}",
            video.url
        );
    }
}

#[test]
fn no_video_when_content_has_none() {
    assert!(extract_youtube_video(None, "<p>Sin vídeo</p>").is_none());
}

#[test]
fn explicit_youtube_url_wins_over_content() {
    let content = r#"<a href="https://youtu.be/contenido111">en content</a>"#;
    let video = extract_youtube_video(Some("https://www.youtube.com/watch?v=explicito22"), content)
        .expect("debe devolver el meta explícito");
    assert_eq!(video.embed_id.as_deref(), Some("explicito22"));
}

#[test]
fn show_episode_meta_extracts_video_from_content() {
    let mut it = item("700", "software", "una-app", "publish");
    it.content_html_raw =
        r#"<p>Vídeo: <iframe src="https://www.youtube.com/embed/abcdefghijk"></iframe></p>"#
            .to_string();
    let meta = map_show_episode_meta(&it);
    let video = meta
        .video
        .expect("debe rellenar meta.video desde el contenido");
    assert_eq!(video.platform, VideoPlatform::Youtube);
    assert_eq!(video.embed_id.as_deref(), Some("abcdefghijk"));
}

// ── Metadatos del CPT podcast ───────────────────────────────────────────

#[test]
fn podcast_meta_maps_all_known_keys() {
    let mut it = item("200", "podcast", "ep-42", "publish");
    it.postmeta = vec![
        meta("number", "42"),
        meta("season", "3"),
        // Anchor: doblemente URL-encoded (%253A = doble encoding de ':').
        meta("mp3-url", "https%253A%252F%252Fcdn.example%252Fep42.mp3"),
        meta("duration", "01:02:03"),
        meta("anchor-guid", "anchor-xyz"),
        meta(
            "_atareao_podcast_audio_length",
            "a:1:{s:5:\"bytes\";i:12345;}",
        ),
        meta("youtube_url", "https://www.youtube.com/watch?v=ytid0000001"),
        meta("transcript-srt", "777"),
    ];

    let m = map_podcast_episode_meta(&it);

    let audio = m.audio.expect("debe rellenar meta.audio");
    // mp3-url doblemente URL-encoded: se decodifica hasta obtener la URL real.
    assert_eq!(audio.url, "https://cdn.example/ep42.mp3");
    assert_eq!(audio.duration, Some(3723), "01:02:03 → 3723 s");
    assert_eq!(audio.guid.as_deref(), Some("anchor-xyz"));
    assert_eq!(audio.size_bytes, Some(12345), "PHP-serialized → bytes");
    assert_eq!(
        audio.mime.as_deref(),
        Some("audio/mpeg"),
        "mime por defecto"
    );

    let video = m.video.expect("youtube_url → meta.video");
    assert_eq!(video.platform, VideoPlatform::Youtube);
    assert_eq!(video.embed_id.as_deref(), Some("ytid0000001"));

    assert_eq!(
        m.custom.get("transcript_srt").and_then(|v| v.as_str()),
        Some("777"),
        "transcript-srt es un ID de adjunto y se conserva en custom"
    );
}

#[test]
fn podcast_meta_decodes_double_url_encoding() {
    let mut it = item("201", "podcast", "ep-43", "publish");
    // Anchor doblemente codificado: %252F → / tras deshacer el doble encoding.
    it.postmeta = vec![meta(
        "mp3-url",
        "https%253A%252F%252Fcdn.example%252Fep43.mp3",
    )];
    let m = map_podcast_episode_meta(&it);
    let audio = m.audio.expect("debe rellenar meta.audio");
    assert_eq!(audio.url, "https://cdn.example/ep43.mp3");
}

#[test]
fn podcast_meta_defaults_mime_when_no_duration() {
    let mut it = item("202", "podcast", "ep-44", "publish");
    it.postmeta = vec![meta("mp3-url", "https://cdn.example/ep44.mp3")];
    let m = map_podcast_episode_meta(&it);
    let audio = m.audio.expect("debe rellenar meta.audio");
    assert_eq!(audio.url, "https://cdn.example/ep44.mp3");
    assert_eq!(audio.mime.as_deref(), Some("audio/mpeg"));
}

#[test]
fn fixture_counts_posts_page_attachment_terms() {
    let items = parse_wxr_file(&fixture_path()).expect("debe parsear el fixture");
    let posts = items.iter().filter(|i| i.post_type == "post").count();
    let pages = items.iter().filter(|i| i.post_type == "page").count();
    let attachments = items.iter().filter(|i| i.post_type == "attachment").count();
    let terms: usize = items.iter().map(|i| i.terms.len()).sum();

    assert_eq!(posts, 2);
    assert_eq!(pages, 1);
    assert_eq!(attachments, 1);
    assert_eq!(terms, 2);
    assert_eq!(items.len(), 4);
}
