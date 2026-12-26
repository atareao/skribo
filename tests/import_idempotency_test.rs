//! Tests de la idempotencia de la importación: reimportar el mismo WXR no debe
//! duplicar episodios ni comments (fase 7).
//!
//! RED: la idempotencia de comments no existe aún; estos tests fallan hasta que
//! `persist_comments()` se implemente idempotente.

use std::collections::HashMap;

use skribo::db::Database;
use skribo::import::persist::persist_posts_batch_with_comments;
use skribo::import::{WxrItem, WxrMeta};
use sqlx::Row;

async fn setup_db() -> (tempfile::TempDir, Database) {
    let dir = tempfile::TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let db = Database::new(&db_path).await.unwrap();
    db.migrate().await.unwrap();
    (dir, db)
}

fn item(post_id: &str, post_type: &str, slug: &str, title: &str) -> WxrItem {
    WxrItem {
        post_id: post_id.to_string(),
        post_type: post_type.to_string(),
        title: title.to_string(),
        slug: slug.to_string(),
        content_html_raw: format!("<h2>{title}</h2><p>Contenido de {slug}.</p>"),
        status: "publish".to_string(),
        post_date: "2020-03-15 10:30:00".to_string(),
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

async fn count(db: &Database, sql: &str) -> i64 {
    let row = sqlx::query(sql).fetch_one(&db.read_pool).await.unwrap();
    row.try_get::<i64, _>("c").unwrap()
}

#[tokio::test]
async fn reimportar_el_mismo_wxr_no_duplica_episodios_ni_comments() {
    let (_dir, db) = setup_db().await;

    let a = item("801", "post", "reimportar-post", "Reimportar post");
    let b = item("802", "post", "otro-post", "Otro post");
    let items = vec![a, b];

    // Primera pasada.
    let rep1 = persist_posts_batch_with_comments(&db, &items, &empty_map())
        .await
        .expect("primera importación no debe fallar");
    assert_eq!(rep1.created, 2, "dos episodios se crean la primera vez");

    let episodes_first = count(&db, "SELECT COUNT(*) AS c FROM episodes").await;
    assert_eq!(episodes_first, 2);
    let comments_first = count(&db, "SELECT COUNT(*) AS c FROM comments").await;
    assert_eq!(comments_first, 0);

    // Segunda pasada: el mismo WXR. No debe duplicar episodios ni comments.
    let rep2 = persist_posts_batch_with_comments(&db, &items, &empty_map())
        .await
        .expect("reimportación no debe fallar");
    assert_eq!(
        rep2.created, 0,
        "segunda pasada no crea episodios nuevos (idempotencia)"
    );
    assert_eq!(
        rep2.already_imported, 2,
        "los dos episodios se reconocen ya importados"
    );
    assert_eq!(rep2.comments_created, 0, "no se crean comments dobles");
    assert_eq!(rep2.comments_skipped, 0, "sin comments para omitir");

    let episodes_second = count(&db, "SELECT COUNT(*) AS c FROM episodes").await;
    assert_eq!(episodes_second, 2, "no se duplica los episodios");
    let comments_second = count(&db, "SELECT COUNT(*) AS c FROM comments").await;
    assert_eq!(comments_second, 0, "no se duplica los comments");
}

#[tokio::test]
async fn comments_se_persisten_y_reimportar_no_duplica() {
    let (_dir, db) = setup_db().await;

    let mut tutorial = item("900", "tutorial", "mi-tutorial-reimportar", "Mi tutorial");
    let mut cap = item(
        "901",
        "capitulo",
        "capitulo-reimportar",
        "Capitulo reimportar",
    );
    cap.parent_id = Some("900".to_string());

    let comment = skribo::import::WxrComment {
        comment_id: "7001".to_string(),
        post_id: "901".to_string(), // el cap (episodio), no el tutorial
        author_name: "Linez".to_string(),
        author_email: Some("linez@example.com".to_string()),
        author_url: None,
        content: "<p>Comentario de import.</p>".to_string(),
        parent_id: None,
        status: "1".to_string(),
        created_at: "2020-03-16 09:00:00".to_string(),
    };
    cap.comments.push(comment.clone());

    let items = vec![tutorial, cap];

    // Primera pasada: el tutorial crea la serie, el capitulo el episodio.
    let rep1 = persist_posts_batch_with_comments(&db, &items, &empty_map())
        .await
        .expect("primera importación no debe fallar");
    assert_eq!(rep1.created, 2, "serie + episodio se crean");
    assert_eq!(rep1.comments_created, 1, "un comment se crea");

    let episodes_first = count(&db, "SELECT COUNT(*) AS c FROM episodes").await;
    assert_eq!(episodes_first, 1);
    let comments_first = count(&db, "SELECT COUNT(*) AS c FROM comments").await;
    assert_eq!(comments_first, 1);

    // Segunda pasada: el mismo lote. No duplica episodios ni comments.
    let rep2 = persist_posts_batch_with_comments(&db, &items, &empty_map())
        .await
        .expect("reimportación no debe fallar");
    assert_eq!(rep2.created, 0, "no episodios nuevos");
    assert_eq!(
        rep2.already_imported, 2,
        "los episodios se reconocen ya importados"
    );
    assert_eq!(rep2.comments_created, 0, "no comments nuevos");
    assert_eq!(rep2.comments_skipped, 1, "el comment se omite (ya existe)");

    let episodes_second = count(&db, "SELECT COUNT(*) AS c FROM episodes").await;
    assert_eq!(episodes_second, 1, "no duplica episodios");
    let comments_second = count(&db, "SELECT COUNT(*) AS c FROM comments").await;
    assert_eq!(comments_second, 1, "no duplica comments");
}
