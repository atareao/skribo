//! Tests de integración para full-text-search (FTS5 `posts_fts`).
//!
//! Escenarios BDD:
//! - Sincronización CRUD: crear/actualizar/borrar refleja en la búsqueda.
//! - Búsqueda insensible a diacríticos (tokenizer `unicode61 remove_diacritics 2`).
//! - Orden por relevancia BM25.
//! - `skribo reindex` reconstruye también el índice FTS.

use skribo::content::db::reindex_all_posts;
use skribo::content::{
    create_post, delete_post, search_posts, update_post, NewPost, PostStatus, PostType,
    SearchPostsQuery, Visibility,
};
use skribo::db::Database;
use tempfile::TempDir;

fn new_post(slug: &str, title: &str, content_md: &str) -> NewPost {
    NewPost {
        featured_media_id: None,
        external_id: None,
        slug: slug.to_string(),
        post_type: PostType::Post,
        title: title.to_string(),
        summary: None,
        content_md: content_md.to_string(),
        status: PostStatus::Draft,
        visibility: Visibility::Public,
        tutorial_id: None,
        chapter_order: 0,
        password_hash: None,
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
    }
}

async fn setup_db() -> (TempDir, Database) {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let db = Database::new(&db_path).await.unwrap();
    db.migrate().await.unwrap();
    (dir, db)
}

fn query_term(term: &str) -> SearchPostsQuery {
    SearchPostsQuery {
        query: term.to_string(),
        limit: 20,
        offset: 0,
        post_type: None,
        status: None,
    }
}

fn new_post_typed(
    slug: &str,
    title: &str,
    content_md: &str,
    post_type: PostType,
    status: PostStatus,
) -> NewPost {
    NewPost {
        featured_media_id: None,
        external_id: None,
        post_type,
        status,
        ..new_post(slug, title, content_md)
    }
}

#[tokio::test]
async fn search_finds_post_after_create_and_not_after_delete() {
    let (_dir, db) = setup_db().await;
    let post = create_post(
        &db.write_pool,
        &new_post("tema-alfa", "Tema alfa", "contenido con zetaunico"),
    )
    .await
    .unwrap();

    let (hits, total) = search_posts(&db.read_pool, &query_term("zetaunico"))
        .await
        .unwrap();
    assert_eq!(total, 1, "tras crear, la búsqueda debe encontrar el post");
    assert_eq!(hits[0].post.id, post.id);

    delete_post(&db.write_pool, &post.id).await.unwrap();

    let (hits, total) = search_posts(&db.read_pool, &query_term("zetaunico"))
        .await
        .unwrap();
    assert_eq!(total, 0, "tras borrar, la búsqueda no debe encontrarlo");
    assert!(hits.is_empty());
}

#[tokio::test]
async fn search_reflects_update_old_term_gone_new_term_found() {
    let (_dir, db) = setup_db().await;
    let post = create_post(
        &db.write_pool,
        &new_post("tema-var", "Tema viejo", "contenido termovacio"),
    )
    .await
    .unwrap();

    let (_, total) = search_posts(&db.read_pool, &query_term("termovacio"))
        .await
        .unwrap();
    assert_eq!(total, 1);

    update_post(
        &db.write_pool,
        &post.id,
        &new_post("tema-var", "Tema nuevo", "contenido termonuevo"),
    )
    .await
    .unwrap();

    let (_, total_old) = search_posts(&db.read_pool, &query_term("termovacio"))
        .await
        .unwrap();
    assert_eq!(total_old, 0, "el término antiguo ya no debe aparecer");

    let (hits, total_new) = search_posts(&db.read_pool, &query_term("termonuevo"))
        .await
        .unwrap();
    assert_eq!(total_new, 1, "el término nuevo debe aparecer");
    assert_eq!(hits[0].post.id, post.id);
}

#[tokio::test]
async fn search_is_diacritic_insensitive() {
    let (_dir, db) = setup_db().await;
    create_post(
        &db.write_pool,
        &new_post(
            "con-tildes",
            "Con tilde",
            "La canción suena y las tíldes importan en información.",
        ),
    )
    .await
    .unwrap();

    // Buscar sin tilde encuentra el texto con tilde.
    for term in ["cancion", "tildes", "informacion"] {
        let (_, total) = search_posts(&db.read_pool, &query_term(term))
            .await
            .unwrap();
        assert_eq!(
            total, 1,
            "buscar '{term}' (sin tilde) debe encontrar el post"
        );
    }
}

#[tokio::test]
async fn search_orders_results_by_bm25_relevance() {
    let (_dir, db) = setup_db().await;

    // Post denso: término repetido en texto corto → mayor relevancia BM25.
    let dense = create_post(
        &db.write_pool,
        &new_post("denso", "Rust", "rust rust rust rust rust rust rust rust"),
    )
    .await
    .unwrap();
    // Post disperso: una sola mención en texto muy largo → menor relevancia.
    let filler = "palabra ".repeat(300);
    let sparse = create_post(
        &db.write_pool,
        &new_post(
            "disperso",
            "Notas varias",
            &format!("{filler} rust {filler}"),
        ),
    )
    .await
    .unwrap();

    let (hits, total) = search_posts(&db.read_pool, &query_term("rust"))
        .await
        .unwrap();
    assert_eq!(total, 2);
    assert_eq!(
        hits[0].post.id,
        dense.id,
        "el post denso debe rankear primero (BM25): {:?}",
        hits.iter()
            .map(|h| (h.post.slug.clone(), h.rank))
            .collect::<Vec<_>>()
    );
    assert_eq!(hits[1].post.id, sparse.id);
    // BM25 en FTS5: menor (más negativo) = más relevante.
    assert!(hits[0].rank < hits[1].rank);
}

#[tokio::test]
async fn reindex_rebuilds_fts_index_after_desync() {
    let (_dir, db) = setup_db().await;
    let post = create_post(
        &db.write_pool,
        &new_post("para-reindex", "Reindex", "contenido termoreindex"),
    )
    .await
    .unwrap();

    // Desincronizar a mano la FTS (borrado directo del índice).
    let row: (i64, String, Option<String>, String) =
        sqlx::query_as("SELECT rowid, title, summary, content_md FROM posts WHERE id = ?")
            .bind(&post.id)
            .fetch_one(&db.write_pool)
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO posts_fts(posts_fts, rowid, title, summary, content_md) \
         VALUES ('delete', ?, ?, ?, ?)",
    )
    .bind(row.0)
    .bind(&row.1)
    .bind(&row.2)
    .bind(&row.3)
    .execute(&db.write_pool)
    .await
    .unwrap();

    let (_, total_before) = search_posts(&db.read_pool, &query_term("termoreindex"))
        .await
        .unwrap();
    assert_eq!(total_before, 0, "precondición: la FTS está desincronizada");

    reindex_all_posts(&db.write_pool).await.unwrap();

    let (_, total_after) = search_posts(&db.read_pool, &query_term("termoreindex"))
        .await
        .unwrap();
    assert_eq!(total_after, 1, "reindex debe reconstruir posts_fts");
}

#[tokio::test]
async fn search_filters_by_post_type() {
    let (_dir, db) = setup_db().await;
    let as_post = create_post(
        &db.write_pool,
        &new_post_typed(
            "filtro-post",
            "Como post",
            "contenido termofiltro",
            PostType::Post,
            PostStatus::Draft,
        ),
    )
    .await
    .unwrap();
    let as_page = create_post(
        &db.write_pool,
        &new_post_typed(
            "filtro-page",
            "Como página",
            "contenido termofiltro",
            PostType::Page,
            PostStatus::Draft,
        ),
    )
    .await
    .unwrap();

    let page_query = SearchPostsQuery {
        post_type: Some(PostType::Page),
        ..query_term("termofiltro")
    };
    let (hits, total) = search_posts(&db.read_pool, &page_query).await.unwrap();
    assert_eq!(total, 1, "filtrar por page debe dejar solo la página");
    assert_eq!(hits[0].post.id, as_page.id);

    let post_query = SearchPostsQuery {
        post_type: Some(PostType::Post),
        ..query_term("termofiltro")
    };
    let (hits, total) = search_posts(&db.read_pool, &post_query).await.unwrap();
    assert_eq!(total, 1, "filtrar por post debe dejar solo el post");
    assert_eq!(hits[0].post.id, as_post.id);
}

#[tokio::test]
async fn search_filters_by_status() {
    let (_dir, db) = setup_db().await;
    create_post(
        &db.write_pool,
        &new_post_typed(
            "filtro-borrador",
            "En borrador",
            "contenido termostatus",
            PostType::Post,
            PostStatus::Draft,
        ),
    )
    .await
    .unwrap();
    let published = create_post(
        &db.write_pool,
        &new_post_typed(
            "filtro-publicado",
            "Publicado",
            "contenido termostatus",
            PostType::Post,
            PostStatus::Published,
        ),
    )
    .await
    .unwrap();

    let published_query = SearchPostsQuery {
        status: Some(PostStatus::Published),
        ..query_term("termostatus")
    };
    let (hits, total) = search_posts(&db.read_pool, &published_query).await.unwrap();
    assert_eq!(
        total, 1,
        "filtrar por published debe dejar solo el publicado"
    );
    assert_eq!(hits[0].post.id, published.id);
}

// ── Endpoint HTTP admin ──────────────────────────────────────────────────────

use axum_test::TestServer;
use serde_json::json;
use skribo::{config::AppConfig, web::create_router};
use std::sync::Arc;

const SESSION_SECRET: &str = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx";

async fn create_test_server() -> (
    TestServer,
    Arc<TempDir>,
    skribo::config::settings::SettingsStore,
) {
    let dir = Arc::new(TempDir::new().unwrap());
    let db_path = dir.path().join("test.db");
    let config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_path: db_path.clone(),
        media_dir: dir.path().join("media"),
        log_level: "info".to_string(),
        log_format: "json".to_string(),
        trust_proxy: false,
    };
    std::fs::create_dir_all(&config.media_dir).unwrap();

    let db = Database::new(&db_path).await.unwrap();
    db.migrate().await.unwrap();

    let settings = skribo::config::settings::SettingsStore::new(&db)
        .await
        .unwrap();
    settings
        .set_many(&[
            ("auth.session_secret", SESSION_SECRET, true, "auth", None),
            ("auth.admin_email", "admin@example.com", false, "auth", None),
            ("auth.setup_completed", "true", false, "auth", None),
        ])
        .await
        .unwrap();
    let value =
        skribo::api::auth::session_cookie_value("admin@example.com", SESSION_SECRET).unwrap();

    let router = create_router(db, config, settings.clone()).await.unwrap();
    let mut server = TestServer::new(router);
    server.add_cookie(cookie::Cookie::new("skribo_session", value));
    (server, dir, settings)
}

#[tokio::test]
async fn search_endpoint_returns_hits_and_400_on_empty_query() {
    let (server, _dir, _settings) = create_test_server().await;

    let created = server
        .post("/api/admin/posts")
        .json(&json!({
            "slug": "por-http",
            "post_type": "post",
            "title": "Por HTTP",
            "content_md": "contenido termovisHTTP",
            "status": "draft",
            "visibility": "public"
        }))
        .await;
    assert_eq!(created.status_code(), 201, "body: {}", created.text());

    let res = server.get("/api/admin/search?q=termovisHTTP").await;
    assert_eq!(res.status_code(), 200, "body: {}", res.text());
    let body: serde_json::Value = res.json();
    assert_eq!(body["total"], 1);
    let items = body["items"].as_array().expect("items array");
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["slug"], "por-http");
    assert!(items[0]["rank"].is_number(), "cada hit expone su rank BM25");

    let empty = server.get("/api/admin/search").await;
    assert_eq!(empty.status_code(), 400, "body: {}", empty.text());

    let blank = server.get("/api/admin/search?q=").await;
    assert_eq!(blank.status_code(), 400, "body: {}", blank.text());
}

#[tokio::test]
async fn search_endpoint_rejects_invalid_filters() {
    let (server, _dir, _settings) = create_test_server().await;

    let bad_type = server
        .get("/api/admin/search?q=algo&post_type=noexiste")
        .await;
    assert_eq!(
        bad_type.status_code(),
        400,
        "post_type inválido debe dar 400; body: {}",
        bad_type.text()
    );

    let bad_status = server.get("/api/admin/search?q=algo&status=noexiste").await;
    assert_eq!(
        bad_status.status_code(),
        400,
        "status inválido debe dar 400; body: {}",
        bad_status.text()
    );
}
