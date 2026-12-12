//! Tests de integración para `posts.external_id` (idempotencia del migrador WP).
//!
//! - Una BD recién migrada expone la columna `external_id` en `posts`.
//! - Dos filas con el mismo `external_id` no nulo violan la unicidad.
//! - Varios `external_id` NULL conviven (índice único parcial).
//! - `get_post_by_id` mapea la columna a `Post.external_id`.

use skribo::{content::get_post_by_id, db::Database};
use sqlx::Row;
use tempfile::TempDir;

async fn migrated_db() -> (Database, TempDir) {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("test.db");
    let db = Database::new(&db_path).await.unwrap();
    db.migrate().await.unwrap();
    (db, dir)
}

async fn insert_post(
    db: &Database,
    id: &str,
    slug: &str,
    external_id: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, external_id) \
         VALUES (?, ?, 'post', 'Titulo', ?)",
    )
    .bind(id)
    .bind(slug)
    .bind(external_id)
    .execute(&db.write_pool)
    .await
    .map(|_| ())
}

#[tokio::test]
async fn fresh_db_has_external_id_column() {
    let (db, _dir) = migrated_db().await;

    let rows = sqlx::query("PRAGMA table_info(posts)")
        .fetch_all(&db.read_pool)
        .await
        .unwrap();
    let names: Vec<String> = rows
        .iter()
        .map(|r| r.try_get::<String, _>("name").unwrap_or_default())
        .collect();

    assert!(
        names.iter().any(|n| n == "external_id"),
        "posts debe tener columna external_id; columnas: {names:?}"
    );
}

#[tokio::test]
async fn duplicate_non_null_external_id_rejected() {
    let (db, _dir) = migrated_db().await;

    insert_post(&db, "id-1", "slug-uno", Some("wp:42"))
        .await
        .expect("primera inserción con external_id debe tener éxito");

    let err = insert_post(&db, "id-2", "slug-dos", Some("wp:42"))
        .await
        .expect_err("segundo external_id duplicado no nulo debe violar la unicidad");

    assert!(
        err.to_string().contains("UNIQUE") || err.to_string().contains("unique"),
        "error esperado de unicidad, obtenido: {err}"
    );
}

#[tokio::test]
async fn multiple_null_external_id_coexist() {
    let (db, _dir) = migrated_db().await;

    insert_post(&db, "id-1", "slug-uno", None)
        .await
        .expect("primer NULL debe tener éxito");
    insert_post(&db, "id-2", "slug-dos", None)
        .await
        .expect("segundo NULL debe coexistir con el primero");
}

#[tokio::test]
async fn get_post_by_id_returns_external_id() {
    let (db, _dir) = migrated_db().await;

    insert_post(&db, "id-seed", "slug-seed", Some("wp:123"))
        .await
        .unwrap();

    let post = get_post_by_id(&db.read_pool, "id-seed").await.unwrap();

    assert_eq!(post.external_id, Some("wp:123".to_string()));
}
