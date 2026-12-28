//! Tests de parseo de `<wp:comment>` del WXR y de la persistencia de comments.
//!
//! RED (fase 1-2): `WxrItem.comments` / `WxrComment` no existen aún, así que el
//! parser no populates los comments: estos tests fallan (compile o assertion),
//! estado RED esperado antes de la implementación.

use skribo::import::wxr::parse_wxr_file;
use std::path::PathBuf;

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/comments.wxr")
}

#[test]
fn parser_reconoce_wp_comment_entries() {
    let items = parse_wxr_file(&fixture_path()).expect("debe parsear el fixture comments");

    // Dos posts. El primero con 4 comments del XML: 3 se parsean (el trash
    // `post-trashed` se omita del parser), el segundo con 1.
    assert_eq!(items.len(), 2, "dos ítems del fixture");

    let first = &items[0];
    assert_eq!(first.post_id, "301");
    assert_eq!(
        first.comments.len(),
        3,
        "el primer ítem lleva 3 comments (la trash se omita)"
    );

    let c0 = &first.comments[0];
    assert_eq!(c0.comment_id, "5001");
    assert_eq!(c0.post_id, "301");
    assert_eq!(c0.author_name, "Linez Linux");
    assert_eq!(c0.author_email.as_deref(), Some("linez@example.com"));
    assert_eq!(c0.author_url, None);
    assert!(c0.content.contains("Primer comentario"));
    assert_eq!(c0.status, "1");
    assert_eq!(c0.parent_id, None);
    assert_eq!(c0.created_at, "2020-05-05 09:00:00");

    // Hilo: comment_parent > 0.
    let c1 = &first.comments[1];
    assert_eq!(c1.comment_id, "5002");
    assert_eq!(c1.status, "0");
    assert_eq!(c1.parent_id, Some("5001".to_string()));

    // Spam.
    let c2 = &first.comments[2];
    assert_eq!(c2.comment_id, "5003");
    assert_eq!(c2.status, "spam");

    // El trash (post-trashed) se omita del parser (no se parsea).
    assert!(
        !first.comments.iter().any(|c| c.comment_id == "5004"),
        "el comment post-trashed se omita"
    );

    // El segundo ítem: un comment aprobado, sin parent.
    let second = &items[1];
    assert_eq!(second.comments.len(), 1);
    assert_eq!(second.comments[0].comment_id, "5010");
    assert_eq!(second.comments[0].status, "1");
}

#[test]
fn parser_tolera_comments_ausentes() {
    // El fixture minimal.wxr no tiene comments: el parser no aborta.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal.wxr");
    let items = parse_wxr_file(&path).expect("debe parsear el fixture minimal");
    assert!(items.iter().all(|it| it.comments.is_empty()));
}
