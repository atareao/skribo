//! Tests de integración de términos y redirecciones del importador (Modelo B).
//!
//! RED (T1.1): los términos se relacionan con **episodios** vía `episode_terms`
//! (no `post_terms`), y las redirecciones apuntan a la ruta canónica del
//! Modelo B (`/{series_slug}/{episode_slug}/`, o `/{page_slug}/` para páginas).
//! Contra los stubs `todo!()` actuales fallan (panic), estado RED esperado.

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
        parent_id: None,
        menu_order: None,
        postmeta: Vec::new(),
        terms,
        thumbnail_id: None,
        attachment_url: None,
        comments: Vec::new(),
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
async fn importa_categoria_y_etiqueta_y_relaciona_con_episodio() {
    let (_dir, db) = setup_db().await;
    let it = item_with_terms(
        "10",
        "hola",
        "https://wp.example/post/hola/",
        vec![
            term("category", "noticias", "Noticias"),
            term("post_tag", "rust", "Rust"),
        ],
    );

    let report = persist_posts_batch(&db, &[it], &empty_map()).await.unwrap();

    assert_eq!(report.created, 1);
    assert_eq!(report.terms_created, 2, "debe crear categoría y etiqueta");

    let rows = sqlx::query("SELECT slug, name, taxonomy FROM terms ORDER BY taxonomy, slug")
        .fetch_all(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].get::<String, _>("taxonomy"), "category");
    assert_eq!(rows[0].get::<String, _>("slug"), "noticias");
    assert_eq!(rows[1].get::<String, _>("taxonomy"), "tag");
    assert_eq!(rows[1].get::<String, _>("slug"), "rust");

    // Relaciones episodio↔término en `episode_terms` (no `post_terms`).
    let rels = sqlx::query(
        "SELECT t.slug FROM episode_terms et \
         JOIN terms t ON t.id = et.term_id \
         JOIN episodes e ON e.id = et.episode_id \
         WHERE e.slug = 'hola' ORDER BY t.slug",
    )
    .fetch_all(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(rels.len(), 2, "el episodio debe tener 2 términos");
    assert_eq!(rels[0].get::<String, _>("slug"), "noticias");
    assert_eq!(rels[1].get::<String, _>("slug"), "rust");
}

#[tokio::test]
async fn reutiliza_termino_existente_por_slug_sin_duplicar() {
    let (_dir, db) = setup_db().await;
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

    let it = item_with_terms(
        "20",
        "post-con-cat",
        "https://wp.example/post/post-con-cat/",
        vec![term("category", "noticias", "Noticias")],
    );

    let report = persist_posts_batch(&db, &[it], &empty_map()).await.unwrap();

    assert_eq!(report.created, 1);
    assert_eq!(report.terms_created, 0, "no debe crear término duplicado");

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM terms WHERE slug = 'noticias'")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(count, 1, "debe seguir habiendo un único término");

    let rel: String = sqlx::query_scalar(
        "SELECT et.term_id FROM episode_terms et \
         JOIN episodes e ON e.id = et.episode_id WHERE e.slug = 'post-con-cat'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(
        rel, "term-pre",
        "la relación apunta al término preexistente"
    );
}

#[tokio::test]
async fn crea_redirect_301_a_ruta_canonica_del_episodio() {
    let (_dir, db) = setup_db().await;
    let it = item_with_terms(
        "30",
        "mi-post",
        "https://example.com/2020/03/mi-post/",
        vec![],
    );

    let report = persist_posts_batch(&db, &[it], &empty_map()).await.unwrap();

    assert_eq!(report.created, 1);
    assert_eq!(report.redirects_created, 1);

    let row = sqlx::query(
        "SELECT from_path, to_path, status_code FROM redirects WHERE from_path = '/2020/03/mi-post/'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(row.get::<String, _>("from_path"), "/2020/03/mi-post/");
    assert_eq!(
        row.get::<String, _>("to_path"),
        "/blog/mi-post/",
        "canonical Modelo B: /{{series_slug}}/{{episode_slug}}/"
    );
    assert_eq!(row.get::<i64, _>("status_code"), 301);
}

#[tokio::test]
async fn crea_redirect_a_ruta_de_pagina() {
    let (_dir, db) = setup_db().await;
    let mut it = item_with_terms("31", "sobre-mi", "https://example.com/old-name/", vec![]);
    it.post_type = "page".to_string();

    let report = persist_posts_batch(&db, &[it], &empty_map()).await.unwrap();

    assert_eq!(report.created, 1);
    assert_eq!(report.redirects_created, 1);

    let row = sqlx::query("SELECT to_path FROM redirects WHERE from_path = '/old-name/'")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(
        row.get::<String, _>("to_path"),
        "/sobre-mi/",
        "canonical de página"
    );
}

#[tokio::test]
async fn no_crea_redirect_cuando_la_raiz_desde_page_id() {
    let (_dir, db) = setup_db().await;
    // Link con query ?page_id=3 (permalink simple de WP) → path raíz "/".
    // NO debe crearse un redirect con from_path == "/" (romparía la home).
    let mut it = item_with_terms(
        "3",
        "privacy-policy",
        "https://wp.example/?page_id=3",
        vec![],
    );
    it.post_type = "page".to_string();

    let report = persist_posts_batch(&db, &[it], &empty_map()).await.unwrap();

    assert_eq!(report.created, 1, "la página se crea igual");
    assert_eq!(
        report.redirects_created, 0,
        "no debe crearse un redirect de la raíz"
    );

    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM redirects")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(count, 0, "no redirects de ningún tipo");
}

#[tokio::test]
async fn si_crea_redirect_con_link_normal_a_ruta() {
    let (_dir, db) = setup_db().await;
    let mut it = item_with_terms("7", "foo", "https://wp.example/foo/bar/", vec![]);
    it.post_type = "page".to_string();

    let report = persist_posts_batch(&db, &[it], &empty_map()).await.unwrap();

    assert_eq!(report.created, 1);
    assert_eq!(
        report.redirects_created, 1,
        "link normal sí crea su redirect"
    );
    let row = sqlx::query("SELECT from_path FROM redirects")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(row.get::<String, _>("from_path"), "/foo/bar/");
}

#[tokio::test]
async fn no_crea_redirect_cuando_la_ruta_coincide() {
    let (_dir, db) = setup_db().await;
    // La ruta canónica de un post (serie blog) es /blog/<slug>/.
    let it = item_with_terms("40", "mi-post", "https://example.com/blog/mi-post/", vec![]);

    let report = persist_posts_batch(&db, &[it], &empty_map()).await.unwrap();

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

    let it = item_with_terms(
        "50",
        "mi-post",
        "https://example.com/2020/03/mi-post/",
        vec![],
    );

    let report = persist_posts_batch(&db, &[it], &empty_map()).await.unwrap();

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
    let it = item_with_terms(
        "60",
        "repetido",
        "https://example.com/2021/repetido/",
        vec![
            term("category", "cat", "Cat"),
            term("post_tag", "tag1", "Tag1"),
        ],
    );

    let r1 = persist_posts_batch(&db, std::slice::from_ref(&it), &empty_map())
        .await
        .unwrap();
    assert_eq!(r1.created, 1);
    assert_eq!(r1.terms_created, 2);
    assert_eq!(r1.redirects_created, 1);

    let r2 = persist_posts_batch(&db, &[it], &empty_map()).await.unwrap();
    assert_eq!(r2.created, 0);
    assert_eq!(r2.already_imported, 1);

    let term_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM terms")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    let redir_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM redirects")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    let rel_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM episode_terms")
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert_eq!(term_count, 2);
    assert_eq!(redir_count, 1);
    assert_eq!(rel_count, 2);
}
