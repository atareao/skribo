//! Tests de integración del grupo 5 del migrador WP: persistencia de posts
//! e idempotencia por `external_id` (`wp:<post_id>`).
//!
//! Escenarios:
//! - 5.1 La importación crea el post con todos los campos y `external_id`.
//! - 5.1 Una segunda pasada sobre el mismo `external_id` no duplica.
//! - 5.2 Colisión de `(post_type, slug)` con otro `external_id`: no
//!   sobrescribe y reporta motivo.
//! - 5.3 Un lote completo se persiste en transacción y es visible.
//! - `NewPost.external_id` se propaga en el INSERT de `create_post`.

use std::collections::HashMap;

use skribo::content::db::create_post;
use skribo::content::{NewPost, PostStatus, PostType, Visibility};
use skribo::db::Database;
use skribo::import::content::convert_wordpress_html;
use skribo::import::persist::{persist_post, persist_posts_batch, PersistOutcome};
use skribo::import::WxrItem;
use sqlx::Row;
use tempfile::TempDir;

async fn setup_db() -> (TempDir, Database) {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let db = Database::new(&db_path).await.unwrap();
    db.migrate().await.unwrap();
    (dir, db)
}

fn wxr_item(post_id: &str, slug: &str, title: &str) -> WxrItem {
    WxrItem {
        post_id: post_id.to_string(),
        post_type: "post".to_string(),
        title: title.to_string(),
        slug: slug.to_string(),
        content_html_raw: format!("<h2>{title}</h2><p>Contenido de {slug}.</p>"),
        status: "publish".to_string(),
        post_date: "2019-03-15 10:30:00".to_string(),
        link: format!("https://example.com/{slug}/"),
        terms: vec![],
        thumbnail_id: None,
        attachment_url: None,
    }
}

fn empty_map() -> HashMap<String, String> {
    HashMap::new()
}

async fn count_posts(db: &Database) -> i64 {
    let row = sqlx::query("SELECT COUNT(*) AS c FROM posts")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    row.try_get::<i64, _>("c").unwrap()
}

#[tokio::test]
async fn import_creates_post_with_all_fields_and_external_id() {
    let (_dir, db) = setup_db().await;
    let item = wxr_item("42", "hola-wp", "Hola WP");
    let converted = convert_wordpress_html(&item.content_html_raw).unwrap();

    let outcome = persist_post(&db.write_pool, &item, &converted, &empty_map())
        .await
        .unwrap();

    let post = match outcome {
        PersistOutcome::Created(post) => post,
        other => panic!("se esperaba Created, fue {other:?}"),
    };
    assert_eq!(post.slug, "hola-wp");
    assert_eq!(post.post_type, "post");
    assert_eq!(post.title, "Hola WP");
    assert_eq!(post.status, "published");
    assert_eq!(post.published_at.as_deref(), Some("2019-03-15 10:30:00"));
    assert_eq!(post.external_id.as_deref(), Some("wp:42"));
    assert!(
        post.content_md.contains("## Hola WP"),
        "content_md debe contener el encabezado en Markdown: {:?}",
        post.content_md
    );
    assert!(
        post.content_html.contains("Hola WP"),
        "content_html precompilado: {:?}",
        post.content_html
    );
    assert!(!post.content_html.contains("<script"));

    // Visible vía read_pool con external_id correcto.
    let row = sqlx::query(
        "SELECT slug, post_type, title, status, published_at, external_id \
         FROM posts WHERE external_id = 'wp:42'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(row.try_get::<String, _>("slug").unwrap(), "hola-wp");
    assert_eq!(row.try_get::<String, _>("post_type").unwrap(), "post");
    assert_eq!(row.try_get::<String, _>("title").unwrap(), "Hola WP");
    assert_eq!(row.try_get::<String, _>("status").unwrap(), "published");
    assert_eq!(
        row.try_get::<String, _>("published_at").unwrap(),
        "2019-03-15 10:30:00"
    );
}

#[tokio::test]
async fn second_import_same_external_id_does_not_duplicate() {
    let (_dir, db) = setup_db().await;
    let item = wxr_item("42", "hola-wp", "Hola WP");
    let converted = convert_wordpress_html(&item.content_html_raw).unwrap();

    let first = persist_post(&db.write_pool, &item, &converted, &empty_map())
        .await
        .unwrap();
    assert!(
        matches!(first, PersistOutcome::Created(_)),
        "primera pasada debe crear: {first:?}"
    );

    let second = persist_post(&db.write_pool, &item, &converted, &empty_map())
        .await
        .unwrap();
    match second {
        PersistOutcome::AlreadyImported { external_id, .. } => {
            assert_eq!(external_id, "wp:42");
        }
        other => panic!("segunda pasada debe ser AlreadyImported, fue {other:?}"),
    }

    assert_eq!(count_posts(&db).await, 1, "no debe haber duplicados");
}

#[tokio::test]
async fn slug_collision_with_other_external_id_skips_without_overwriting() {
    let (_dir, db) = setup_db().await;
    let original = wxr_item("1", "mismo-slug", "Original");
    let converted = convert_wordpress_html(&original.content_html_raw).unwrap();
    let first = persist_post(&db.write_pool, &original, &converted, &empty_map())
        .await
        .unwrap();
    assert!(matches!(first, PersistOutcome::Created(_)));

    let intruder = wxr_item("2", "mismo-slug", "Intruso");
    let converted2 = convert_wordpress_html(&intruder.content_html_raw).unwrap();
    let outcome = persist_post(&db.write_pool, &intruder, &converted2, &empty_map())
        .await
        .unwrap();

    match outcome {
        PersistOutcome::Skipped {
            external_id,
            reason,
            ..
        } => {
            assert_eq!(external_id, "wp:2");
            assert!(
                reason.contains("slug"),
                "el motivo debe mencionar la colisión de slug: {reason}"
            );
        }
        other => panic!("colisión debe ser Skipped, fue {other:?}"),
    }

    // La fila existente no se modifica.
    let row = sqlx::query(
        "SELECT title, external_id FROM posts WHERE post_type = 'post' AND slug = 'mismo-slug'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(row.try_get::<String, _>("title").unwrap(), "Original");
    assert_eq!(row.try_get::<String, _>("external_id").unwrap(), "wp:1");
    assert_eq!(count_posts(&db).await, 1);
}

#[tokio::test]
async fn batch_persists_all_and_is_visible() {
    let (_dir, db) = setup_db().await;
    let mut page = wxr_item("43", "una-page", "Una página");
    page.post_type = "page".to_string();
    let mut draft = wxr_item("44", "un-borrador", "Un borrador");
    draft.status = "draft".to_string();
    let items = vec![wxr_item("42", "hola-wp", "Hola WP"), page, draft];

    let report = persist_posts_batch(&db, &items, &empty_map())
        .await
        .unwrap();

    assert_eq!(report.created, 3, "los tres ítems del lote deben crearse");
    assert_eq!(report.already_imported, 0);
    assert!(
        report.skipped.is_empty(),
        "sin omitidos: {:?}",
        report.skipped
    );

    // Visible vía read_pool (commit de la transacción del lote).
    assert_eq!(count_posts(&db).await, 3);
    for external_id in ["wp:42", "wp:43", "wp:44"] {
        let row = sqlx::query("SELECT COUNT(*) AS c FROM posts WHERE external_id = ?")
            .bind(external_id)
            .fetch_one(&db.read_pool)
            .await
            .unwrap();
        assert_eq!(
            row.try_get::<i64, _>("c").unwrap(),
            1,
            "debe persistir {external_id}"
        );
    }
    // El borrador queda en draft sin published_at; la página como page.
    let draft_row =
        sqlx::query("SELECT status, published_at FROM posts WHERE external_id = 'wp:44'")
            .fetch_one(&db.read_pool)
            .await
            .unwrap();
    assert_eq!(draft_row.try_get::<String, _>("status").unwrap(), "draft");
    assert!(draft_row
        .try_get::<Option<String>, _>("published_at")
        .unwrap()
        .is_none());
    let page_row = sqlx::query("SELECT post_type FROM posts WHERE external_id = 'wp:43'")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(page_row.try_get::<String, _>("post_type").unwrap(), "page");
}

#[tokio::test]
async fn new_post_external_id_round_trips_through_create_post() {
    let (_dir, db) = setup_db().await;
    let input = NewPost {
        external_id: Some("wp:99".to_string()),
        slug: "via-new-post".to_string(),
        post_type: PostType::Post,
        title: "Vía NewPost".to_string(),
        summary: None,
        content_md: "# Título\n\nTexto.".to_string(),
        status: PostStatus::Draft,
        visibility: Visibility::Public,
        tutorial_id: None,
        chapter_order: 0,
        password_hash: None,
        featured_media_id: None,
        // SEO fields
        meta_title: None,
        meta_description: None,
        canonical_url: None,
        og_title: None,
        og_description: None,
        og_image_id: None,
        robots_noindex: 0,
        focus_keyword: None,
        template_name: None,
        podcast: None,
        software: None,
        term_slugs: vec![],
    };

    let post = create_post(&db.write_pool, &input).await.unwrap();
    assert_eq!(post.external_id.as_deref(), Some("wp:99"));

    // Y sin external_id (compatibilidad API admin) sigue funcionando.
    let sin_external = NewPost {
        external_id: None,
        slug: "sin-external".to_string(),
        post_type: PostType::Post,
        title: "Sin external".to_string(),
        summary: None,
        content_md: "Texto.".to_string(),
        status: PostStatus::Draft,
        visibility: Visibility::Public,
        tutorial_id: None,
        chapter_order: 0,
        password_hash: None,
        featured_media_id: None,
        // SEO fields
        meta_title: None,
        meta_description: None,
        canonical_url: None,
        og_title: None,
        og_description: None,
        og_image_id: None,
        robots_noindex: 0,
        focus_keyword: None,
        template_name: None,
        podcast: None,
        software: None,
        term_slugs: vec![],
    };
    let post2 = create_post(&db.write_pool, &sin_external).await.unwrap();
    assert_eq!(post2.external_id, None);
}

#[tokio::test]
async fn item_con_error_no_aborta_el_lote() {
    let (_dir, db) = setup_db().await;
    let ok1 = wxr_item("70", "valido-uno", "Válido uno");
    // Slug inválido (espacios): error aislado de conversión/validación del ítem.
    let bad = wxr_item("71", "slug invalido", "Roto");
    let ok2 = wxr_item("72", "valido-dos", "Válido dos");

    let report = persist_posts_batch(&db, &[ok1, bad, ok2], &empty_map())
        .await
        .expect("un ítem con error no debe abortar el resto del lote");

    assert_eq!(report.created, 2, "los ítems válidos deben importarse");
    assert_eq!(count_posts(&db).await, 2);
    assert_eq!(
        report.errors.len(),
        1,
        "el ítem roto se registra como error"
    );
    assert_eq!(report.errors[0].external_id, "wp:71");
    assert!(!report.errors[0].reason.is_empty());
}
