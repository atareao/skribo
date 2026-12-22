//! Tests de metadatos 1:1 y sincronización de términos (escenario admin-posts).

use skribo::content::db::{get_admin_post, get_podcast_meta, get_software_meta, get_term_slugs};
use skribo::content::{
    create_post, update_post, NewPost, PodcastMeta, PostStatus, PostType, SoftwareMeta, Visibility,
};
use skribo::{db::Database, error::AppError};
use tempfile::TempDir;

async fn setup_db() -> (TempDir, Database) {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let db = Database::new(&db_path).await.unwrap();
    db.migrate().await.unwrap();
    (dir, db)
}

fn base_post(slug: &str) -> NewPost {
    NewPost {
        featured_media_id: None,
        external_id: None,
        slug: slug.to_string(),
        post_type: PostType::Post,
        title: "Titulo".to_string(),
        summary: None,
        content_md: "Texto.".to_string(),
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

async fn insert_term(db: &Database, slug: &str) {
    let id = uuid::Uuid::now_v7().to_string();
    sqlx::query("INSERT INTO terms (id, slug, name, taxonomy) VALUES (?, ?, ?, 'tag')")
        .bind(&id)
        .bind(slug)
        .bind(slug)
        .execute(&db.write_pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn admin_post_incluye_metadatos_podcast() {
    let (_dir, db) = setup_db().await;
    let mut input = base_post("episodio-1");
    input.post_type = PostType::Podcast;
    input.podcast = Some(PodcastMeta {
        audio_url: "https://example.com/ep1.mp3".to_string(),
        audio_type: "audio/mpeg".to_string(),
        duration_seconds: 1234,
        episode_number: Some(7),
        season_number: Some(2),
        episode_type: Some("full".to_string()),
        explicit: true,
        guid: Some("guid-ep1".to_string()),
    });
    let post = create_post(&db.write_pool, &input).await.unwrap();

    let meta = get_podcast_meta(&db.read_pool, &post.id).await.unwrap();
    let meta = meta.expect("debe existir fila en podcast_episodes");
    assert_eq!(meta.audio_url, "https://example.com/ep1.mp3");
    assert_eq!(meta.audio_type, "audio/mpeg");
    assert_eq!(meta.duration_seconds, 1234);
    assert_eq!(meta.episode_number, Some(7));
    assert_eq!(meta.season_number, Some(2));
    assert_eq!(meta.episode_type.as_deref(), Some("full"));
    assert_eq!(meta.guid.as_deref(), Some("guid-ep1"));
    assert!(meta.explicit);

    let admin = get_admin_post(&db.read_pool, &post.id).await.unwrap();
    assert_eq!(admin.post.slug, "episodio-1");
    let podcast = admin
        .podcast
        .as_ref()
        .expect("podcast presente en respuesta admin");
    assert_eq!(podcast.audio_url, "https://example.com/ep1.mp3");
    assert_eq!(podcast.episode_type.as_deref(), Some("full"));
    assert_eq!(podcast.guid.as_deref(), Some("guid-ep1"));
    assert!(podcast.explicit);

    // La serialización aplana Post y expone podcast + term_slugs en la raíz.
    let value = serde_json::to_value(&admin).unwrap();
    assert_eq!(value["slug"], "episodio-1");
    assert_eq!(value["podcast"]["audio_url"], "https://example.com/ep1.mp3");
    assert_eq!(value["podcast"]["episode_type"], "full");
    assert_eq!(value["podcast"]["guid"], "guid-ep1");
    assert_eq!(value["term_slugs"], serde_json::json!([]));
}

#[tokio::test]
async fn admin_post_incluye_metadatos_software() {
    let (_dir, db) = setup_db().await;
    let mut input = base_post("mi-app");
    input.post_type = PostType::Software;
    input.software = Some(SoftwareMeta {
        version: "1.2.3".to_string(),
        license: Some("MIT".to_string()),
        repository_url: Some("https://example.com/repo".to_string()),
        download_url: None,
        changelog_md: Some("# Cambios".to_string()),
        requirements_md: None,
        platform: Some("linux".to_string()),
        architecture: Some("x86_64".to_string()),
    });
    let post = create_post(&db.write_pool, &input).await.unwrap();

    let meta = get_software_meta(&db.read_pool, &post.id).await.unwrap();
    let meta = meta.expect("debe existir fila en software_profiles");
    assert_eq!(meta.version, "1.2.3");
    assert_eq!(meta.license.as_deref(), Some("MIT"));
    assert_eq!(
        meta.repository_url.as_deref(),
        Some("https://example.com/repo")
    );
    assert_eq!(meta.changelog_md.as_deref(), Some("# Cambios"));
    assert_eq!(meta.platform.as_deref(), Some("linux"));
    assert_eq!(meta.architecture.as_deref(), Some("x86_64"));
    assert!(meta.download_url.is_none());
    assert!(meta.requirements_md.is_none());

    let admin = get_admin_post(&db.read_pool, &post.id).await.unwrap();
    let software = admin
        .software
        .as_ref()
        .expect("software presente en respuesta admin");
    assert_eq!(software.version, "1.2.3");
    assert_eq!(
        software.repository_url.as_deref(),
        Some("https://example.com/repo")
    );
    assert_eq!(software.changelog_md.as_deref(), Some("# Cambios"));
    assert_eq!(software.architecture.as_deref(), Some("x86_64"));
    assert!(software.download_url.is_none());
    assert!(software.requirements_md.is_none());
    assert!(admin.podcast.is_none());
}

#[tokio::test]
async fn admin_post_sin_metadatos_devuelve_none_y_sin_terminos() {
    let (_dir, db) = setup_db().await;
    let post = create_post(&db.write_pool, &base_post("sin-meta"))
        .await
        .unwrap();

    assert!(get_podcast_meta(&db.read_pool, &post.id)
        .await
        .unwrap()
        .is_none());
    assert!(get_software_meta(&db.read_pool, &post.id)
        .await
        .unwrap()
        .is_none());
    assert!(get_term_slugs(&db.read_pool, &post.id)
        .await
        .unwrap()
        .is_empty());

    let admin = get_admin_post(&db.read_pool, &post.id).await.unwrap();
    assert!(admin.podcast.is_none());
    assert!(admin.software.is_none());
    assert!(admin.term_slugs.is_empty());

    // Sin metadatos, las claves se omiten en la serialización.
    let value = serde_json::to_value(&admin).unwrap();
    assert!(value.get("podcast").is_none());
    assert!(value.get("software").is_none());
}

#[tokio::test]
async fn update_post_sincroniza_terminos_ignorando_inexistentes() {
    let (_dir, db) = setup_db().await;
    for slug in ["rust", "sqlite", "web"] {
        insert_term(&db, slug).await;
    }

    let mut input = base_post("con-terminos");
    input.term_slugs = vec!["rust".to_string(), "sqlite".to_string()];
    let post = create_post(&db.write_pool, &input).await.unwrap();
    assert_eq!(
        get_term_slugs(&db.read_pool, &post.id).await.unwrap(),
        vec!["rust".to_string(), "sqlite".to_string()]
    );

    let mut update = input.clone();
    update.term_slugs = vec![
        "sqlite".to_string(),
        "web".to_string(),
        "inexistente".to_string(),
    ];
    update_post(&db.write_pool, &post.id, &update)
        .await
        .unwrap();

    // Sincronización completa: quedan exactamente los existentes pedidos.
    assert_eq!(
        get_term_slugs(&db.read_pool, &post.id).await.unwrap(),
        vec!["sqlite".to_string(), "web".to_string()]
    );
    let admin = get_admin_post(&db.read_pool, &post.id).await.unwrap();
    assert_eq!(
        admin.term_slugs,
        vec!["sqlite".to_string(), "web".to_string()]
    );
}

#[tokio::test]
async fn admin_post_podcast_explicit_false_roundtrip() {
    let (_dir, db) = setup_db().await;
    let mut input = base_post("episodio-clean");
    input.post_type = PostType::Podcast;
    input.podcast = Some(PodcastMeta {
        audio_url: "https://example.com/clean.mp3".to_string(),
        audio_type: "audio/mpeg".to_string(),
        duration_seconds: 60,
        episode_number: None,
        season_number: None,
        episode_type: Some("full".to_string()),
        explicit: false,
        guid: None,
    });
    let post = create_post(&db.write_pool, &input).await.unwrap();

    let admin = get_admin_post(&db.read_pool, &post.id).await.unwrap();
    let podcast = admin.podcast.expect("podcast presente");
    assert!(!podcast.explicit);
    assert_eq!(podcast.guid, None);
}

#[tokio::test]
async fn get_admin_post_inexistente_devuelve_not_found() {
    let (_dir, db) = setup_db().await;
    let err = get_admin_post(&db.read_pool, "no-existe")
        .await
        .unwrap_err();
    assert!(matches!(err, AppError::NotFound(_)));
}
