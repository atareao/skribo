//! Pruebas de comment repo (thread, status transitions, mastodon fields).
//! T1.14 de `openspec/changes/series-episodes-refactor/tasks.md`.

use skribo::content::repos::{
    approve_comment, count_pending_comments, count_recent_by_ip_comment as count_recent_by_ip,
    create_comment, create_comment_from_activitypub, delete_comment, get_by_id_comment,
    get_thread_comment, list_by_episode_comment, list_comments, reply_comment, set_status_comment,
    CommentFilter, NewComment,
};
use skribo::models::comment::{ActivityPubNote, CommentStatus};
use sqlx::SqlitePool;
use tempfile::TempDir;

async fn test_pool() -> (SqlitePool, TempDir) {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            sqlx::sqlite::SqliteConnectOptions::new()
                .filename(&db_path)
                .create_if_missing(true)
                .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
                .foreign_keys(true),
        )
        .await
        .unwrap();
    sqlx::migrate!("./migrations").run(&pool).await.unwrap();
    // Clean seeded data so tests start from a known state
    sqlx::query("DELETE FROM comments")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM episodes")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM series")
        .execute(&pool)
        .await
        .unwrap();
    // Create a series + episode to satisfy FK (comments reference episodes)
    sqlx::query(
        "INSERT INTO series (id, slug, type, title, status) VALUES (1, 's1', 'post', 'Series 1', 'draft')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO episodes (id, series_id, number, season, slug, title, content_md, content_html, status, meta, sort_order, created_at, updated_at)
         VALUES (1, 1, 1, 1, 'ep-1', 'Episode 1', '# hi', '<p>hi</p>', 'draft', '{}', 0, '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&pool)
    .await
    .unwrap();
    (pool, dir)
}

fn new_comment(episode_id: i64, parent_id: Option<i64>, author: &str, body: &str) -> NewComment {
    NewComment {
        episode_id,
        parent_id,
        author_name: author.to_string(),
        author_email: Some("test@example.com".to_string()),
        author_url: None,
        content_md: body.to_string(),
        content_html: format!("<p>{}</p>", body),
        status: CommentStatus::Pending,
        mastodon_url: None,
        mastodon_account: None,
        ip_hash: Some("hash123".to_string()),
        user_agent: Some("test-agent".to_string()),
    }
}

#[tokio::test]
async fn comment_repo_create_and_get() {
    let (pool, _dir) = test_pool().await;
    let c = new_comment(1, None, "Alice", "Hello world");
    let created = create_comment(&pool, &c).await.unwrap();
    assert_eq!(created.author_name, "Alice");
    assert_eq!(created.episode_id, 1);
    assert_eq!(created.status, CommentStatus::Pending);
    assert!(created.parent_id.is_none());

    let got = get_by_id_comment(&pool, &created.id.to_string())
        .await
        .unwrap();
    assert_eq!(got.content_md, "Hello world");
    assert_eq!(got.ip_hash.as_deref(), Some("hash123"));
}

#[tokio::test]
async fn comment_repo_reply_and_thread() {
    let (pool, _dir) = test_pool().await;
    let parent = create_comment(&pool, &new_comment(1, None, "Alice", "Parent"))
        .await
        .unwrap();
    let _reply = create_comment(&pool, &new_comment(1, Some(parent.id), "Bob", "Reply"))
        .await
        .unwrap();

    let thread = get_thread_comment(&pool, 1).await.unwrap();
    assert_eq!(thread.len(), 1, "one root comment");
    assert_eq!(thread[0].comment.author_name, "Alice");
    assert_eq!(thread[0].children.len(), 1, "one reply");
    assert_eq!(thread[0].children[0].comment.author_name, "Bob");
    assert_eq!(thread[0].children[0].comment.parent_id, Some(parent.id));
}

#[tokio::test]
async fn comment_repo_status_transition() {
    let (pool, _dir) = test_pool().await;
    let created = create_comment(&pool, &new_comment(1, None, "Alice", "Needs approval"))
        .await
        .unwrap();
    assert_eq!(created.status, CommentStatus::Pending);

    let approved = approve_comment(&pool, &created.id.to_string())
        .await
        .unwrap();
    assert_eq!(approved.status, CommentStatus::Approved);

    let spam = set_status_comment(&pool, &created.id.to_string(), CommentStatus::Spam)
        .await
        .unwrap();
    assert_eq!(spam.status, CommentStatus::Spam);

    // list_by_episode respects status filter
    let approved_list = list_by_episode_comment(&pool, 1, Some(CommentStatus::Approved))
        .await
        .unwrap();
    assert_eq!(approved_list.len(), 0);
    let spam_list = list_by_episode_comment(&pool, 1, Some(CommentStatus::Spam))
        .await
        .unwrap();
    assert_eq!(spam_list.len(), 1);
}

#[tokio::test]
async fn comment_repo_mastodon_fields_round_trip() {
    let (pool, _dir) = test_pool().await;
    let mut c = new_comment(1, None, "@alice@mastodon.social", "Federated hello");
    c.mastodon_url = Some("https://mastodon.social/@alice/12345".to_string());
    c.mastodon_account = Some("@alice@mastodon.social".to_string());
    c.status = CommentStatus::Approved;

    let created = create_comment(&pool, &c).await.unwrap();
    assert_eq!(created.status, CommentStatus::Approved);
    assert_eq!(
        created.mastodon_url.as_deref(),
        Some("https://mastodon.social/@alice/12345")
    );
    assert_eq!(
        created.mastodon_account.as_deref(),
        Some("@alice@mastodon.social")
    );

    let got = get_by_id_comment(&pool, &created.id.to_string())
        .await
        .unwrap();
    assert_eq!(got.mastodon_url, created.mastodon_url);
    assert_eq!(got.mastodon_account, created.mastodon_account);
}

#[tokio::test]
async fn comment_repo_delete() {
    let (pool, _dir) = test_pool().await;
    let created = create_comment(&pool, &new_comment(1, None, "Alice", "bye"))
        .await
        .unwrap();
    delete_comment(&pool, &created.id.to_string())
        .await
        .unwrap();
    let err = get_by_id_comment(&pool, &created.id.to_string()).await;
    assert!(err.is_err());
}

#[tokio::test]
async fn comment_repo_rejects_cross_episode_reply() {
    let (pool, _dir) = test_pool().await;

    // Create a second episode in a different series context (same series is fine for FK)
    sqlx::query(
        "INSERT INTO episodes (id, series_id, number, season, slug, title, content_md, content_html, status, meta, sort_order, created_at, updated_at)
         VALUES (2, 1, 2, 1, 'ep-2', 'Episode 2', '# hi', '<p>hi</p>', 'draft', '{}', 1, '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&pool)
    .await
    .unwrap();

    let parent = create_comment(&pool, &new_comment(1, None, "Alice", "Parent on ep1"))
        .await
        .unwrap();

    let err = create_comment(
        &pool,
        &new_comment(2, Some(parent.id), "Bob", "Cross-episode reply"),
    )
    .await
    .unwrap_err();

    match err {
        skribo::error::AppError::Validation(msg) => {
            assert!(
                msg.contains("cross-episode") || msg.contains("otro episodio"),
                "unexpected message: {msg}"
            );
        }
        other => panic!("expected Validation error, got: {other:?}"),
    }
}

#[tokio::test]
async fn comment_repo_rejects_reply_to_missing_parent() {
    let (pool, _dir) = test_pool().await;

    let err = create_comment(&pool, &new_comment(1, Some(99999), "Bob", "Orphan reply"))
        .await
        .unwrap_err();

    match err {
        skribo::error::AppError::Validation(msg) => {
            assert!(msg.contains("parent_id"), "unexpected message: {msg}");
        }
        other => panic!("expected Validation error, got: {other:?}"),
    }
}

#[tokio::test]
async fn comment_repo_rejects_empty_author_name() {
    let (pool, _dir) = test_pool().await;
    let mut c = new_comment(1, None, "   ", "Hello");
    c.author_name = "   ".to_string();
    let err = create_comment(&pool, &c).await.unwrap_err();
    match err {
        skribo::error::AppError::Validation(msg) => {
            assert!(msg.contains("author_name"), "unexpected message: {msg}");
        }
        other => panic!("expected Validation error, got: {other:?}"),
    }
}

#[tokio::test]
async fn comment_repo_rejects_empty_content() {
    let (pool, _dir) = test_pool().await;
    let mut c = new_comment(1, None, "Alice", "");
    c.content_md = "   ".to_string();
    c.content_html = "   ".to_string();
    let err = create_comment(&pool, &c).await.unwrap_err();
    match err {
        skribo::error::AppError::Validation(msg) => {
            assert!(
                msg.contains("content_md") || msg.contains("content_html"),
                "unexpected message: {msg}"
            );
        }
        other => panic!("expected Validation error, got: {other:?}"),
    }
}

#[tokio::test]
async fn comment_repo_get_thread_handles_preexisting_cycle_without_error() {
    let (pool, _dir) = test_pool().await;

    // Insert a cycle via raw SQL (bypassing repo validation). Disable FK checks so we can
    // create a parent_id cycle even if a self-referential FK exists.
    sqlx::query("PRAGMA foreign_keys = OFF")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO comments (id, episode_id, parent_id, author_name, content_md, content_html, status, created_at, updated_at)
         VALUES (100, 1, 101, 'CycleA', 'a', '<p>a</p>', 'approved', '2026-01-01 00:00:00', '2026-01-01 00:00:00')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO comments (id, episode_id, parent_id, author_name, content_md, content_html, status, created_at, updated_at)
         VALUES (101, 1, 100, 'CycleB', 'b', '<p>b</p>', 'approved', '2026-01-01 00:00:01', '2026-01-01 00:00:01')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("PRAGMA foreign_keys = ON")
        .execute(&pool)
        .await
        .unwrap();

    // Should not loop forever or error; depth guard / missing roots prevents blowup.
    let thread = get_thread_comment(&pool, 1).await.unwrap();
    // Neither is a root (both have parent_id), so the thread may be empty.
    // The key assertion is: no error / no infinite loop.
    assert!(thread.len() <= 2);
}

#[tokio::test]
async fn comment_repo_list_with_filter_and_pagination() {
    let (pool, _dir) = test_pool().await;
    // Crea 3 comentarios: 2 pending, 1 approved
    let c1 = create_comment(&pool, &new_comment(1, None, "A", "uno"))
        .await
        .unwrap();
    let _c2 = create_comment(&pool, &new_comment(1, None, "B", "dos"))
        .await
        .unwrap();
    let c3 = create_comment(&pool, &new_comment(1, None, "C", "tres"))
        .await
        .unwrap();
    approve_comment(&pool, &c3.id.to_string()).await.unwrap();

    // list_comments con filtro de pending + limit/offset
    let filter = CommentFilter {
        episode_id: Some(1),
        status: Some(CommentStatus::Pending),
        search: None,
        limit: 1,
        offset: 0,
    };
    let page = list_comments(&pool, &filter).await.unwrap();
    assert_eq!(page.total, 2);
    assert_eq!(page.items.len(), 1);
    assert_eq!(page.limit, 1);
    assert_eq!(page.offset, 0);
    // segundo page
    let page2 = list_comments(
        &pool,
        &CommentFilter {
            offset: 1,
            ..filter.clone()
        },
    )
    .await
    .unwrap();
    assert_eq!(page2.items.len(), 1);
    assert_ne!(page.items[0].id, page2.items[0].id);

    // filtro por búsqueda vacía
    let page_search = list_comments(
        &pool,
        &CommentFilter {
            episode_id: Some(1),
            status: None,
            search: Some("Alice-ish".to_string()),
            limit: 10,
            offset: 0,
        },
    )
    .await
    .unwrap();
    assert_eq!(page_search.total, 0);

    // búsqueda que sí matchea
    let page_search2 = list_comments(
        &pool,
        &CommentFilter {
            episode_id: Some(1),
            status: None,
            search: Some("uno".to_string()),
            limit: 10,
            offset: 0,
        },
    )
    .await
    .unwrap();
    assert_eq!(page_search2.total, 1);
    assert_eq!(page_search2.items[0].id, c1.id);
}

#[tokio::test]
async fn comment_repo_count_pending() {
    let (pool, _dir) = test_pool().await;
    let _ = create_comment(&pool, &new_comment(1, None, "A", "uno"))
        .await
        .unwrap();
    let c2 = create_comment(&pool, &new_comment(1, None, "B", "dos"))
        .await
        .unwrap();
    let _ = create_comment(&pool, &new_comment(1, None, "C", "tres"))
        .await
        .unwrap();
    approve_comment(&pool, &c2.id.to_string()).await.unwrap();

    let pending = count_pending_comments(&pool).await.unwrap();
    assert_eq!(pending, 2);
}

#[tokio::test]
async fn comment_repo_reply_creates_approved_comment() {
    let (pool, _dir) = test_pool().await;
    let parent = create_comment(&pool, &new_comment(1, None, "Alice", "hola"))
        .await
        .unwrap();
    let reply = reply_comment(&pool, parent.id, "Admin", "gracias")
        .await
        .unwrap();
    assert_eq!(reply.parent_id, Some(parent.id));
    assert_eq!(reply.episode_id, parent.episode_id);
    assert_eq!(reply.status, CommentStatus::Approved);
    assert_eq!(reply.author_name, "Admin");
}

#[tokio::test]
async fn comment_repo_create_from_activitypub_dedupes() {
    let (pool, _dir) = test_pool().await;
    let note = ActivityPubNote {
        id: "https://mastodon.social/users/alice/statuses/123".to_string(),
        note_type: Some("Note".to_string()),
        attributed_to: "https://mastodon.social/@alice".to_string(),
        content: "<p>Hola desde Mastodon</p>".to_string(),
        published: "2026-01-01T00:00:00Z".to_string(),
        in_reply_to: None,
    };

    let c1 = create_comment_from_activitypub(&pool, 1, &note)
        .await
        .unwrap();
    assert_eq!(c1.status, CommentStatus::Approved);
    assert_eq!(c1.mastodon_url.as_deref(), Some(note.id.as_str()));
    assert_eq!(c1.author_name, "alice");

    // segunda vez: mismo mastodon_url => devuelve el existente
    let c2 = create_comment_from_activitypub(&pool, 1, &note)
        .await
        .unwrap();
    assert_eq!(c2.id, c1.id);

    let all = list_by_episode_comment(&pool, 1, None).await.unwrap();
    assert_eq!(all.len(), 1);
}

#[tokio::test]
async fn comment_repo_count_recent_by_ip() {
    let (pool, _dir) = test_pool().await;
    for i in 0..3 {
        let mut c = new_comment(1, None, "A", &format!("msg {i}"));
        c.ip_hash = Some("ip-a".to_string());
        create_comment(&pool, &c).await.unwrap();
    }
    let mut other = new_comment(1, None, "B", "other");
    other.ip_hash = Some("ip-b".to_string());
    create_comment(&pool, &other).await.unwrap();

    let since = (chrono::Utc::now() - chrono::Duration::hours(1))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let count_a = count_recent_by_ip(&pool, "ip-a", &since).await.unwrap();
    let count_b = count_recent_by_ip(&pool, "ip-b", &since).await.unwrap();
    let count_none = count_recent_by_ip(&pool, "missing", &since).await.unwrap();
    assert_eq!(count_a, 3);
    assert_eq!(count_b, 1);
    assert_eq!(count_none, 0);

    // Old window excludes everything
    let future = (chrono::Utc::now() + chrono::Duration::hours(1))
        .format("%Y-%m-%d %H:%M:%S")
        .to_string();
    let count_future = count_recent_by_ip(&pool, "ip-a", &future).await.unwrap();
    assert_eq!(count_future, 0);
}
