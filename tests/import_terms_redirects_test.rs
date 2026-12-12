//! Tests de integración de los grupos 7-8 del migrador WP:
//! términos (categorías/etiquetas) y redirecciones 301.

use std::collections::HashMap;

use skribo::db::Database;
use skribo::import::persist::persist_posts_batch;
use skribo::import::{WxrItem, WxrTerm};
use sqlx::Row;
use tempfile::TempDir;

async fn setup_db() -> (TempDir, Database) {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let db = Database::new(&db_path).await.unwrap();
    db.migrate().await.unwrap();
    (dir, db)
}

fn item_with_terms(post_id: &str, slug: &str, link: &str, terms: Vec<WxrTerm>) -> WxrItem {
    WxrItem {
        post_id: post_id.to_string(),
        post_type: "post".to_string(),
        title: format!("Post {post_id}"),
        slug: slug.to_string(),
        content_html_raw: "<p>Contenido.</p>".to_string(),
        status: "publish".to_string(),
        post_date: "2020-03-15 10:30:00".to_string(),
        link: link.to_string(),
        terms,
        thumbnail_id: None,
        attachment_url: None,
    }
}

fn term(taxonomy: &str, slug: &str, name: &str) -> WxrTerm {
    WxrTerm {
        taxonomy: taxonomy.to_string(),
        slug: slug.to_string(),
        name: name.to_string(),
    }
}

fn empty_map() -> HashMap<String, String> {
    HashMap::new()
}

#[tokio::test]
async fn importa_categoria_y_etiqueta_y_asocia_al_post() {
    let (_dir, db) = setup_db().await;
    let item = item_with_terms(
        "10",
        "hola",
        "https://wp.example/post/hola/",
        vec![
            term("category", "noticias", "Noticias"),
            term("post_tag", "rust", "Rust"),
        ],
    );

    let report = persist_posts_batch(&db.write_pool, &[item], &empty_map())
        .await
        .unwrap();

    assert_eq!(report.created, 1);
    assert_eq!(report.terms_created, 2, "debe crear categoría y etiqueta");

    let rows = sqlx::query("SELECT slug, name, taxonomy FROM terms ORDER BY taxonomy, slug")
        .fetch_all(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get::<String, _>("taxonomy"), "category");
    assert_eq!(rows[0].get::<String, _>("slug"), "noticias");
    assert_eq!(rows[0].get::<String, _>("name"), "Noticias");
    assert_eq!(rows[1].get::<String, _>("taxonomy"), "tag");
    assert_eq!(rows[1].get::<String, _>("slug"), "rust");
    assert_eq!(rows[1].get::<String, _>("name"), "Rust");

    // Relaciones post_terms
    let rels = sqlx::query(
        "SELECT t.slug, t.taxonomy FROM post_terms pt \
         JOIN terms t ON t.id = pt.term_id \
         JOIN posts p ON p.id = pt.post_id \
         WHERE p.external_id = 'wp:10' ORDER BY t.taxonomy, t.slug",
    )
    .fetch_all(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(rels.len(), 2);
    assert_eq!(rels[0].get::<String, _>("slug"), "noticias");
    assert_eq!(rels[1].get::<String, _>("slug"), "rust");
}

#[tokio::test]
async fn reutiliza_termino_existente_por_slug_sin_duplicar() {
    let (_dir, db) = setup_db().await;
    // Término preexistente (mismo slug).
    let now = "2026-01-01 00:00:00";
    sqlx::query(
        "INSERT INTO terms (id, slug, name, taxonomy, description, parent_id, created_at, updated_at) \
         VALUES ('term-pre', 'noticias', 'Noticias vieja', 'category', NULL, NULL, ?, ?)",
    )
    .bind(now)
    .bind(now)
    .execute(&db.write_pool)
    .await
    .unwrap();

    let item = item_with_terms(
        "20",
        "post-con-cat",
        "https://wp.example/post/post-con-cat/",
        vec![term("category", "noticias", "Noticias")],
    );

    let report = persist_posts_batch(&db.write_pool, &[item], &empty_map())
        .await
        .unwrap();

    assert_eq!(report.created, 1);
    assert_eq!(report.terms_created, 0, "no debe crear término duplicado");

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM terms WHERE slug = 'noticias'")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(count, 1, "debe seguir habiendo un único término");

    // La relación apunta al término preexistente.
    let rel: String = sqlx::query_scalar(
        "SELECT pt.term_id FROM post_terms pt \
         JOIN posts p ON p.id = pt.post_id WHERE p.external_id = 'wp:20'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(rel, "term-pre");
}

#[tokio::test]
async fn crea_redirect_301_cuando_permalink_difiere_de_canonica() {
    let (_dir, db) = setup_db().await;
    let item = item_with_terms(
        "30",
        "mi-post",
        "https://example.com/2020/03/mi-post/",
        vec![],
    );

    let report = persist_posts_batch(&db.write_pool, &[item], &empty_map())
        .await
        .unwrap();

    assert_eq!(report.created, 1);
    assert_eq!(report.redirects_created, 1);

    let row = sqlx::query(
        "SELECT from_path, to_path, status_code FROM redirects WHERE from_path = '/2020/03/mi-post/'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(row.get::<String, _>("from_path"), "/2020/03/mi-post/");
    assert_eq!(row.get::<String, _>("to_path"), "/post/mi-post/");
    assert_eq!(row.get::<i64, _>("status_code"), 301);
}

#[tokio::test]
async fn no_crea_redirect_cuando_la_ruta_coincide() {
    let (_dir, db) = setup_db().await;
    // La ruta canónica de un post en skribo es /post/<slug>/
    let item = item_with_terms("40", "mi-post", "https://example.com/post/mi-post/", vec![]);

    let report = persist_posts_batch(&db.write_pool, &[item], &empty_map())
        .await
        .unwrap();

    assert_eq!(report.created, 1);
    assert_eq!(report.redirects_created, 0);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM redirects")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn redirect_preexistente_no_se_sobrescribe() {
    let (_dir, db) = setup_db().await;
    let now = "2026-01-01 00:00:00";
    sqlx::query(
        "INSERT INTO redirects (id, from_path, to_path, status_code, created_at, updated_at) \
         VALUES ('r1', '/2020/03/mi-post/', '/destino/manual/', 302, ?, ?)",
    )
    .bind(now)
    .bind(now)
    .execute(&db.write_pool)
    .await
    .unwrap();

    let item = item_with_terms(
        "50",
        "mi-post",
        "https://example.com/2020/03/mi-post/",
        vec![],
    );

    let report = persist_posts_batch(&db.write_pool, &[item], &empty_map())
        .await
        .unwrap();

    assert_eq!(report.created, 1);
    assert_eq!(report.redirects_created, 0, "no debe contar como creada");
    let row = sqlx::query(
        "SELECT to_path, status_code FROM redirects WHERE from_path = '/2020/03/mi-post/'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(row.get::<String, _>("to_path"), "/destino/manual/");
    assert_eq!(row.get::<i64, _>("status_code"), 302);
}

#[tokio::test]
async fn segunda_importacion_no_duplica_terminos_ni_redirects() {
    let (_dir, db) = setup_db().await;
    let item = item_with_terms(
        "60",
        "repetido",
        "https://example.com/2021/repetido/",
        vec![
            term("category", "cat", "Cat"),
            term("post_tag", "tag1", "Tag1"),
        ],
    );

    let r1 = persist_posts_batch(&db.write_pool, std::slice::from_ref(&item), &empty_map())
        .await
        .unwrap();
    assert_eq!(r1.created, 1);
    assert_eq!(r1.terms_created, 2);
    assert_eq!(r1.redirects_created, 1);

    let r2 = persist_posts_batch(&db.write_pool, &[item], &empty_map())
        .await
        .unwrap();
    assert_eq!(r2.created, 0);
    assert_eq!(r2.already_imported, 1);
    // No nuevas filas
    let term_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM terms")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    let redir_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM redirects")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    let rel_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM post_terms")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(term_count, 2);
    assert_eq!(redir_count, 1);
    assert_eq!(rel_count, 2);
}
