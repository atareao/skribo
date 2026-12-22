//! Test de integración de reindex (escenario spec markdown-pipeline).

use skribo::content::db::reindex_all_posts;
use skribo::content::{create_post, NewPost, PostStatus, PostType, Visibility};
use skribo::{config::AppConfig, db::Database};
use tempfile::TempDir;

#[tokio::test]
async fn test_reindex_rebuilds_content_html_for_all_posts() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let _config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        database_path: db_path.clone(),
        media_dir: dir.path().join("media"),
        log_level: "info".to_string(),
        log_format: "json".to_string(),
        trust_proxy: false,
    };
    let db = Database::new(&db_path).await.unwrap();
    db.migrate().await.unwrap();

    let input = NewPost {
        featured_media_id: None,
        external_id: None,
        slug: "hola".to_string(),
        post_type: PostType::Post,
        title: "Hola".to_string(),
        summary: None,
        content_md: "# Título\n\nTexto.".to_string(),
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
    };
    let post = create_post(&db.write_pool, &input).await.unwrap();

    // Simular desincronización (content_html corrupto)
    sqlx::query("UPDATE posts SET content_html = '<p>viejo</p>' WHERE id = ?")
        .bind(&post.id)
        .execute(&db.write_pool)
        .await
        .unwrap();

    let count = reindex_all_posts(&db.write_pool).await.unwrap();
    assert_eq!(count, 1);

    let row: (String,) = sqlx::query_as("SELECT content_html FROM posts WHERE id = ?")
        .bind(&post.id)
        .fetch_one(&db.read_pool)
        .await
        .unwrap();
    assert!(
        row.0.contains("Título"),
        "html should be rebuilt: {}",
        row.0
    );
    assert!(
        !row.0.contains("viejo"),
        "old html should be gone: {}",
        row.0
    );
}
