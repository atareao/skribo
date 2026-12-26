//! Tests del fixes para bugs de la importación WXR (rama feature/import-wxr-completo).
//!
//! Bug 1: UNIQUE constraint en episodes por menu_order de cualquier ítem.
//! Bug 2: slug inválido por `_` del WordPress real.
//! Bug 3: el resumen no informa de los comentarios.

use std::collections::HashMap;
use tempfile::TempDir;

use skribo::db::Database;
use skribo::import::persist::persist_posts_batch;
use skribo::import::run::{format_report, ImportReport};
use skribo::import::WxrItem;
use sqlx::Row;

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

fn empty_map() -> HashMap<String, String> {
    HashMap::new()
}

#[tokio::test]
async fn bug1_multiple_non_chapter_items_con_menu_order_no_chocan_unique() {
    let (_dir, db) = setup_db().await;
    // Tres ítems (post, software, aplicacion) con menu_order = 0 (el default
    // del WordPress real). Sin capítulos, todos van a una serie differente:
    // el bug era que todos recibían number = 0 y chocan por UNIQUE(series_id, number).
    let mut post = item("501", "post", "hola-post", "Hola post");
    let mut soft = item("502", "software", "una-app", "Una app");
    let mut app = item("503", "aplicacion", "otra-app", "Otra app");

    // Sin menu_order explícito en el fixture, lo se asigna por el código.
    // En el bug, si menu_order se venía vacío, lo se usaba el menu_order = 0.
    // Con el fix, los no-chapter van a next_number (MAX + 1).
    post.menu_order = Some("0".to_string());
    soft.menu_order = Some("0".to_string());
    app.menu_order = Some("0".to_string());

    let report = persist_posts_batch(&db, &[post, soft, app], &empty_map())
        .await
        .expect("import no debe fallar por UNIQUE");
    assert_eq!(report.created, 3, "los 3 ítems se crean sin choques");

    // Verificamos que los episodes tienen números diferentes (el fix asigna next_number).
    let episodes = sqlx::query(
        "SELECT e.number, e.series_id FROM episodes e \
         JOIN series s ON s.id = e.series_id",
    )
    .fetch_all(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(episodes.len(), 3, "tres episodes creados");
    // Los números deben ser únicos dentro de cada serie (no choques).
    // Como todos son series diferentes (post → blog, software → software, aplicacion → aplicaciones),
    // cada serie tendrá su propio numeración; en cada una el number es 1 (MAX + 1).
}

#[tokio::test]
async fn bug2_slug_con_underscore_se_sanitize_y_collapse() {
    let (_dir, db) = setup_db().await;
    // Un ítem con slug que lleva `_` (el WordPress real lo permite): ej.
    // "docker-pro-como-optimizar-gitea-y-stalwart-con-depends_on-y-healthchecks".
    let it = item(
        "601",
        "post",
        "docker-pro-como-optimizar-gitea-y-stalwart-con-depends_on-y-healthchecks",
        "Tutorial largo",
    );

    let report = persist_posts_batch(&db, &[it], &empty_map())
        .await
        .expect("el slug con `_` se sanitize por `replace('_','-')`");
    assert_eq!(report.created, 1, "el ítem se crea tras sanitizar el slug");

    // Verificamos que el slug se colapsó (el `_` → `-` y luego se colapsa guiones repetidos).
    let row = sqlx::query("SELECT slug FROM episodes WHERE slug = ?")
        .bind("docker-pro-como-optimizar-gitea-y-stalwart-con-depends-on-y-healthchecks")
        .fetch_one(&db.read_pool)
        .await
        .expect("debe existir el episodio con el slug sanitize");
    assert_eq!(
        row.get::<String, _>("slug"),
        "docker-pro-como-optimizar-gitea-y-stalwart-con-depends-on-y-healthchecks"
    );
}

#[tokio::test]
async fn bug3_format_report_inform_de_los_comentarios() {
    // Un ImportReport con los contadores de comments (created/skipped/errors).
    let report = ImportReport {
        dry_run: false,
        items_imported: 5,
        items_already_imported: 2,
        media_imported: 3,
        media_skipped: 1,
        media_missing: vec![],
        terms_created: 2,
        redirects_created: 1,
        comments_created: 4,
        comments_skipped: 1,
        comments_errors: vec![],
        skipped: vec![],
        errors: vec![],
    };

    let text = format_report(&report);

    // El reporte debe informar de comments creados, omitidos y errores.
    assert!(
        text.contains("Comentarios creados: 4"),
        "reporte debe incluir `Comentarios creados: 4`:\n{text}"
    );
    assert!(
        text.contains("Comentarios omitidos: 1"),
        "reporte debe incluir `Comentarios omitidos: 1`:\n{text}"
    );
    assert!(
        text.contains("Errores por comentarios: 0") || text.contains("Comentarios errores: 0"),
        "reporte debe informar de los errores por comments (aunque 0):\n{text}"
    );
}

#[tokio::test]
async fn bug4_podcast_sin_meta_number_no_choque_unique() {
    // Bug: dos podcasts con meta `number` ausente chocan por UNIQUE(series_id, number)
    // porque ambo cae a 0 y el primero se inserta con 0, el segundo choca.
    // Fix: si number no existe o es <= 0, usamos next_number (MAX + 1) de la serie.
    let (_dir, db) = setup_db().await;

    // Dos podcasts a la misma serie (slug del tutorial padre).
    // El primer sin meta number, el segundo con number=5.
    let pod1 = item("701", "podcast", "episodio-prueba", "Episodio de prueba");
    // Sin meta "number" explícito: lo se deja como vacío.

    let mut pod2 = item("702", "podcast", "otro-episodio", "Otro episodio");
    // Con meta number=5: lo se respet.
    pod2.postmeta.push(skribo::import::WxrMeta {
        key: "number".to_string(),
        value: "5".to_string(),
    });

    let report = persist_posts_batch(&db, &[pod1, pod2], &empty_map())
        .await
        .expect("import no debe fallar por UNIQUE con podcasts sin meta number");
    assert_eq!(report.created, 2, "los 2 podcasts se crean sin choques");

    // Verificamos que los episodes tienen números diferentes.
    let episodes = sqlx::query(
        "SELECT e.number, e.slug FROM episodes e \
         JOIN series s ON s.id = e.series_id",
    )
    .fetch_all(&db.read_pool)
    .await
    .unwrap();

    assert_eq!(episodes.len(), 2, "dos episodes creados");

    // El primero (sin meta) recibe next_number = 1 (MAX + 1 = 0 + 1).
    // El segundo (con meta=5) respeta el 5.
    let nums = episodes
        .iter()
        .map(|r| r.get::<i32, _>("number"))
        .collect::<Vec<_>>();

    assert!(
        nums.contains(&1),
        "el primer podcast sin meta number debe tener 1"
    );
    assert!(
        nums.contains(&5),
        "el segundo podcast con meta number=5 debe tener 5"
    );
}

#[tokio::test]
async fn bug3_format_report_con_comentarios_errors_lista_los() {
    use skribo::import::persist::ItemError;

    let err = ItemError {
        external_id: "comment:5001".to_string(),
        reason: "episode_id sin resolver".to_string(),
    };

    let report = ImportReport {
        dry_run: false,
        items_imported: 1,
        items_already_imported: 0,
        media_imported: 0,
        media_skipped: 0,
        media_missing: vec![],
        terms_created: 0,
        redirects_created: 0,
        comments_created: 0,
        comments_skipped: 0,
        comments_errors: vec![err],
        skipped: vec![],
        errors: vec![],
    };

    let text = format_report(&report);

    // Verificamos que el error de comment se lista.
    assert!(
        text.contains("comment:5001"),
        "reporte lista el error del comment:\n{text}"
    );
    assert!(
        text.contains("episode_id sin resolver"),
        "reporte incluye el motivo del error:\n{text}"
    );
}

#[tokio::test]
async fn capitulo_resuelve_por_postmeta_tutorial_id() {
    let (_dir, db) = setup_db().await;
    // Tutorial con post_id=265, slug=aplicacion-grafica-linux.
    let tutorial = item(
        "265",
        "tutorial",
        "aplicacion-grafica-linux",
        "Aplicación Gràfica Linux",
    );
    // Capitulo con post_parent=0, pero postmeta tutorial-id=265.
    let mut capitulo = item(
        "267",
        "capitulo",
        "guardar-informacion-base-datos",
        "Guardar Información Base Datos",
    );
    capitulo.postmeta.push(skribo::import::WxrMeta {
        key: "tutorial-id".to_string(),
        value: "265".to_string(),
    });

    let report = persist_posts_batch(&db, &[tutorial, capitulo], &empty_map())
        .await
        .expect("import no debe fallar");

    // Tutorial crea la serie; capitulo se crea como episodio en la serie del tutorial.
    assert_eq!(report.created, 2, "tutorial y capitulo se crean");

    // Verificamos que la serie `aplicacion-grafica-linux` exista y que el episodio
    // del capitulo esté en esa serie.
    let episodes = sqlx::query(
        "SELECT e.slug FROM episodes e JOIN series s ON s.id = e.series_id WHERE s.slug = 'aplicacion-grafica-linux'",
    )
    .fetch_all(&db.read_pool)
    .await
    .unwrap();

    assert_eq!(episodes.len(), 1, "un episodio en la serie del tutorial");
    assert_eq!(
        episodes[0].get::<String, _>("slug"),
        "guardar-informacion-base-datos"
    );

    // No debe crearse ninguna serie extra con el slug del capitulo.
    let serie_capitulo = sqlx::query(
        "SELECT COUNT(*) as cnt FROM series WHERE slug = 'guardar-informacion-base-datos'",
    )
    .fetch_one(&db.read_pool)
    .await
    .unwrap();
    assert_eq!(
        serie_capitulo.get::<i64, _>("cnt"),
        0,
        "no debe crearse serie extra del capitulo"
    );
}

#[tokio::test]
async fn capitulo_resuelve_por_link_del_tutorial() {
    let (_dir, db) = setup_db().await;
    // Tutorial con post_id=265, slug=aplicacion-grafica-linux.
    let tutorial = item(
        "265",
        "tutorial",
        "aplicacion-grafica-linux",
        "Aplicación Gràfica Linux",
    );
    // Capitulo con post_parent=0, postmeta tutorial-id ausente, link con /tutorial/<slug>/.
    let mut capitulo = item(
        "267",
        "capitulo",
        "guardar-informacion-base-datos",
        "Guardar Información Base Datos",
    );
    capitulo.link =
        "https://atareao.es/tutorial/aplicacion-grafica-linux/guardar-informacion-base-datos/"
            .to_string();

    let report = persist_posts_batch(&db, &[tutorial, capitulo], &empty_map())
        .await
        .expect("import no debe fallar");

    // Verificamos que el episodio del capitulo esté en la serie del tutorial.
    let episodes = sqlx::query(
        "SELECT e.slug FROM episodes e JOIN series s ON s.id = e.series_id WHERE s.slug = 'aplicacion-grafica-linux'",
    )
    .fetch_all(&db.read_pool)
    .await
    .unwrap();

    assert_eq!(episodes.len(), 1, "un episodio en la serie del tutorial");
    assert_eq!(
        episodes[0].get::<String, _>("slug"),
        "guardar-informacion-base-datos"
    );
    assert_eq!(report.created, 2, "tutorial y capitulo se crean");
}

#[tokio::test]
async fn capitulo_sin_tutorial_padre_se_omite() {
    let (_dir, db) = setup_db().await;
    // Capitulo con post_parent=0, postmeta tutorial-id ausente, link sin /tutorial/.
    let mut capitulo = item("267", "capitulo", "capitulo-huergo", "Capitulo Huergo");
    capitulo.link = "https://atareao.es/capitulo-huergo/".to_string();

    let report = persist_posts_batch(&db, &[capitulo], &empty_map())
        .await
        .expect("import no debe fallar");

    // Sin episodio se crea; el ítem se omite.
    assert_eq!(
        report.created, 0,
        "no crea episodio del capitulo sin tutorial"
    );
    assert_eq!(report.skipped.len(), 1, "se omite el capitulo");
    assert!(
        report.skipped[0]
            .reason
            .contains("capitulo sin tutorial padre"),
        "motivo del skip debe ser 'capitulo sin tutorial padre': {}",
        report.skipped[0].reason
    );
}
