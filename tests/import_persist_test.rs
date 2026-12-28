//! Tests de integración de la persistencia del importador al **Modelo B**.
//!
//! RED (T1.1): la importación debe escribir en `series`/`episodes`/`pages`
//! (y sus relaciones en `episode_terms`), NUNCA en la tabla `posts` ni en
//! `podcast_episodes`/`software_profiles`. Contra los stubs `todo!()` actuales
//! estos tests fallan (panic), estado RED esperado antes de T1.2/T1.3.

use std::collections::HashMap;

use skribo::db::Database;
use skribo::import::persist::persist_posts_batch;
use skribo::import::{WxrItem, WxrMeta};
use sqlx::Row;
use tempfile::TempDir;

async fn setup_db() -> (TempDir, Database) {
    let dir = TempDir::new().unwrap();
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

async fn count(db: &Database, table: &str) -> i64 {
    let sql = format!("SELECT COUNT(*) AS c FROM {table}");
    let row = sqlx::query(&sql).fetch_one(&db.read_pool).await.unwrap();
    row.try_get::<i64, _>("c").unwrap()
}

#[tokio::test]
async fn post_creates_blog_series_and_episode_not_post() {
    let (_dir, db) = setup_db().await;
    let it = item("101", "post", "hola-wp", "Hola WP");

    let report = persist_posts_batch(&db, &[it], &empty_map())
        .await
        .expect("import no debe fallar");
    assert_eq!(report.created, 1, "un episodio creado");

    // Serie `blog` (type post) creada.
    let series = sqlx::query("SELECT type, status FROM series WHERE slug = 'blog'")
        .fetch_one(&db.read_pool)
        .await
        .expect("debe existir la serie `blog`");
    assert_eq!(series.get::<String, _>("type"), "post");

    // Episodio asociado a la serie blog.
    let ep = sqlx::query(
        "SELECT e.slug, e.status FROM episodes e \
         JOIN series s ON s.id = e.series_id WHERE s.slug = 'blog'",
    )
    .fetch_all(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(ep.len(), 1, "un episodio en la serie blog");
    assert_eq!(ep[0].get::<String, _>("slug"), "hola-wp");
    assert_eq!(ep[0].get::<String, _>("status"), "published");

    // Modelo A NO debe usarse: ni filas en `posts` (más allá de las migradas).
    assert_eq!(count(&db, "posts").await, 0, "no se escribe en `posts`");
}

#[tokio::test]
async fn page_creates_row_in_pages_only() {
    let (_dir, db) = setup_db().await;
    let it = item("102", "page", "sobre-mi", "Sobre mí");

    let report = persist_posts_batch(&db, &[it], &empty_map())
        .await
        .expect("import no debe fallar");
    assert_eq!(report.created, 1, "una página creada");

    let row = sqlx::query("SELECT title, status FROM pages WHERE slug = 'sobre-mi'")
        .fetch_one(&db.read_pool)
        .await
        .expect("debe existir la fila en `pages`");
    assert_eq!(row.get::<String, _>("title"), "Sobre mí");

    assert_eq!(
        count(&db, "episodes").await,
        0,
        "una página no crea episodios"
    );
    assert_eq!(count(&db, "posts").await, 0, "no se escribe en `posts`");
}

#[tokio::test]
async fn podcast_item_creates_series_and_episode_with_audio_meta() {
    let (_dir, db) = setup_db().await;
    let mut it = item("200", "podcast", "ep-42", "Episodio 42");
    it.postmeta = vec![
        meta("number", "42"),
        meta("season", "3"),
        meta("mp3-url", "https%253A%252F%252Fcdn.example%252Fep42.mp3"),
        meta("duration", "00:10:00"),
        meta("anchor-guid", "anchor-xyz"),
    ];

    let report = persist_posts_batch(&db, &[it], &empty_map())
        .await
        .expect("import no debe fallar");
    assert_eq!(report.created, 1);

    let series = sqlx::query("SELECT type FROM series WHERE slug = 'podcast'")
        .fetch_one(&db.read_pool)
        .await
        .expect("debe existir la serie `podcast`");
    assert_eq!(series.get::<String, _>("type"), "podcast");

    let row = sqlx::query(
        "SELECT e.number, e.season, e.meta FROM episodes e \
         JOIN series s ON s.id = e.series_id WHERE s.slug = 'podcast'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(row.get::<i64, _>("number"), 42);
    assert_eq!(row.get::<i64, _>("season"), 3);

    let meta: serde_json::Value =
        serde_json::from_str(&row.get::<String, _>("meta")).expect("meta es JSON");
    let audio = meta.get("audio").expect("meta.audio presente");
    assert_eq!(
        audio.get("url").and_then(|v| v.as_str()),
        Some("https://cdn.example/ep42.mp3")
    );
    assert_eq!(audio.get("duration").and_then(|v| v.as_i64()), Some(600));
    assert_eq!(
        audio.get("guid").and_then(|v| v.as_str()),
        Some("anchor-xyz")
    );

    assert_eq!(count(&db, "posts").await, 0, "no se escribe en `posts`");
}

#[tokio::test]
async fn tutorial_and_chapters_create_one_series_and_numbered_episodes() {
    let (_dir, db) = setup_db().await;
    let tutorial = item("300", "tutorial", "mi-tutorial", "Mi tutorial");
    let mut ch1 = item("301", "chapter", "capitulo-uno", "Capítulo uno");
    ch1.parent_id = Some("300".to_string());
    ch1.menu_order = Some("1".to_string());
    let mut ch2 = item("302", "chapter", "capitulo-dos", "Capítulo dos");
    ch2.parent_id = Some("300".to_string());
    ch2.menu_order = Some("2".to_string());

    let report = persist_posts_batch(&db, &[tutorial, ch1, ch2], &empty_map())
        .await
        .expect("import no debe fallar");
    assert_eq!(report.created, 3, "tutorial + 2 capítulos");

    // Una sola serie (type show) para el tutorial.
    let series = sqlx::query("SELECT id, type FROM series WHERE slug = 'mi-tutorial'")
        .fetch_one(&db.read_pool)
        .await
        .expect("debe existir una serie por tutorial");
    assert_eq!(series.get::<String, _>("type"), "show");

    let episodes =
        sqlx::query("SELECT slug, number FROM episodes WHERE series_id = ? ORDER BY number")
            .bind(series.get::<i64, _>("id"))
            .fetch_all(&db.read_pool)
            .await
            .unwrap();
    assert_eq!(episodes.len(), 2, "dos capítulos como episodios");
    assert_eq!(episodes[0].get::<String, _>("slug"), "capitulo-uno");
    assert_eq!(episodes[1].get::<String, _>("slug"), "capitulo-dos");
}

#[tokio::test]
async fn software_item_creates_show_series_with_video_from_content() {
    let (_dir, db) = setup_db().await;
    let mut it = item("400", "software", "una-app", "Una app");
    it.content_html_raw =
        r#"<p>Vídeo: <iframe src="https://www.youtube.com/embed/abcdefghijk"></iframe></p>"#
            .to_string();

    let report = persist_posts_batch(&db, &[it], &empty_map())
        .await
        .expect("import no debe fallar");
    assert_eq!(report.created, 1);

    let series = sqlx::query("SELECT type FROM series WHERE slug = 'software'")
        .fetch_one(&db.read_pool)
        .await
        .expect("debe existir la serie `software`");
    assert_eq!(series.get::<String, _>("type"), "show");

    let row = sqlx::query(
        "SELECT e.meta FROM episodes e JOIN series s ON s.id = e.series_id WHERE s.slug = 'software'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    let meta: serde_json::Value = serde_json::from_str(&row.get::<String, _>("meta")).unwrap();
    let video = meta.get("video").expect("meta.video presente");
    assert_eq!(
        video.get("platform").and_then(|v| v.as_str()),
        Some("youtube")
    );
    assert_eq!(
        video.get("embed_id").and_then(|v| v.as_str()),
        Some("abcdefghijk")
    );
}

#[tokio::test]
async fn reimport_is_idempotent() {
    let (_dir, db) = setup_db().await;
    let items = vec![
        item("101", "post", "hola-wp", "Hola WP"),
        item("102", "page", "sobre-mi", "Sobre mí"),
        item("200", "podcast", "ep-1", "Episodio 1"),
    ];

    let first = persist_posts_batch(&db, &items, &empty_map())
        .await
        .unwrap();
    assert_eq!(first.created, 3);
    let series_after_first = count(&db, "series").await;
    let episodes_after_first = count(&db, "episodes").await;
    let pages_after_first = count(&db, "pages").await;

    let second = persist_posts_batch(&db, &items, &empty_map())
        .await
        .unwrap();
    assert_eq!(second.created, 0, "nada nuevo en la segunda pasada");
    assert_eq!(second.already_imported, 3, "los 3 ítems ya importados");

    assert_eq!(
        count(&db, "series").await,
        series_after_first,
        "sin series duplicadas"
    );
    assert_eq!(
        count(&db, "episodes").await,
        episodes_after_first,
        "sin episodios duplicados"
    );
    assert_eq!(
        count(&db, "pages").await,
        pages_after_first,
        "sin páginas duplicadas"
    );
}
