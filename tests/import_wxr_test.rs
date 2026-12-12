//! Tests de integración del parser WXR y del mapeo de tipos/estados.

use std::collections::HashMap;
use std::path::PathBuf;

use skribo::content::models::{PostStatus, PostType};
use skribo::import::wxr::{
    map_post_type, map_status, parse_wxr_bytes, parse_wxr_file, MappedStatus,
};

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal.wxr")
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
    assert_eq!(first.terms[0].name, "Noticias");
    assert_eq!(first.terms[1].taxonomy, "post_tag");
    assert_eq!(first.terms[1].slug, "rust");
    assert_eq!(first.terms[1].name, "Rust");

    // El segundo post ejercita el unescape de entidades en texto plano.
    let second = &items[1];
    assert_eq!(second.title, "Segundo post & más");
    assert_eq!(second.slug, "segundo-post");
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
fn parse_wxr_tolerates_missing_fields() {
    let xml = r#"<?xml version="1.0"?><rss xmlns:wp="http://wordpress.org/export/1.2/"><channel><item><title>Solo titulo</title><wp:post_id>7</wp:post_id></item></channel></rss>"#;
    let items = parse_wxr_bytes(xml.as_bytes()).expect("no debe fallar con campos ausentes");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].title, "Solo titulo");
    assert_eq!(items[0].post_id, "7");
    assert_eq!(items[0].slug, "");
    assert_eq!(items[0].status, "");
    assert!(items[0].terms.is_empty());
    assert_eq!(items[0].thumbnail_id, None);
    assert_eq!(items[0].attachment_url, None);
    // Tipo ausente -> post por defecto.
    assert_eq!(
        map_post_type(&items[0].post_type, &HashMap::new()),
        PostType::Post
    );
}

#[test]
fn map_post_type_builtin_custom_and_default() {
    let empty: HashMap<String, String> = HashMap::new();
    assert_eq!(map_post_type("post", &empty), PostType::Post);
    assert_eq!(map_post_type("page", &empty), PostType::Page);
    // Custom sin mapa → post por defecto.
    assert_eq!(map_post_type("portfolio", &empty), PostType::Post);
    assert_eq!(map_post_type("attachment", &empty), PostType::Post);
    assert_eq!(map_post_type("", &empty), PostType::Post);

    let mut custom = HashMap::new();
    custom.insert("portfolio".to_string(), "page".to_string());
    custom.insert("receta".to_string(), "note".to_string());
    assert_eq!(map_post_type("portfolio", &custom), PostType::Page);
    assert_eq!(map_post_type("receta", &custom), PostType::Note);
    // El mapa no sobrescribe los builtin.
    let mut conflicting = HashMap::new();
    conflicting.insert("post".to_string(), "page".to_string());
    assert_eq!(map_post_type("post", &conflicting), PostType::Post);
    // Valor mapeado inválido → post por defecto.
    let mut invalid = HashMap::new();
    invalid.insert("portfolio".to_string(), "inexistente".to_string());
    assert_eq!(map_post_type("portfolio", &invalid), PostType::Post);
}

#[test]
fn map_status_publish_draft_and_skip() {
    assert_eq!(map_status("publish"), MappedStatus::Published);
    assert_eq!(map_status("draft"), MappedStatus::Draft);
    assert_eq!(map_status("pending"), MappedStatus::Draft);
    assert_eq!(map_status("future"), MappedStatus::Draft);
    assert_eq!(map_status("private"), MappedStatus::Draft);
    assert_eq!(map_status("trash"), MappedStatus::Skip);
    assert_eq!(map_status("auto-draft"), MappedStatus::Skip);
    assert_eq!(map_status("inherit"), MappedStatus::Skip);
    // Case-insensitive y con espacios.
    assert_eq!(map_status(" Publish "), MappedStatus::Published);
    assert_eq!(map_status("TRASH"), MappedStatus::Skip);

    // Conversión a PostStatus de skribo.
    assert_eq!(
        skribo::import::wxr::mapped_status_to_post_status(MappedStatus::Published),
        Some(PostStatus::Published)
    );
    assert_eq!(
        skribo::import::wxr::mapped_status_to_post_status(MappedStatus::Draft),
        Some(PostStatus::Draft)
    );
    assert_eq!(
        skribo::import::wxr::mapped_status_to_post_status(MappedStatus::Skip),
        None
    );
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
