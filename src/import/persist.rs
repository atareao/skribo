//! Persistencia idempotente de posts importados desde WordPress.
//!
//! Reglas (grupo 5 del migrador):
//! - Upsert por `external_id` (`wp:<post_id>`): si ya existe, se omite.
//! - Colisión de `(post_type, slug)` con otro `external_id`: no se sobrescribe;
//!   se omite y se registra el motivo.
//! - Escritura transaccional por lotes en el `write_pool`.
//! - Grupos 7-8: términos (`category`/`post_tag`) reutilizados por slug y
//!   redirecciones 301 desde el permalink WP a la ruta canónica de skribo.
//!   Ambas se crean dentro de la misma transacción que el post; una fila
//!   `redirects` preexistente nunca se sobrescribe.

use std::collections::HashMap;

use sqlx::{Row, SqlitePool};

use crate::content::db::normalize_and_validate_slug;
use crate::content::models::{PostStatus, PostType};
use crate::error::{AppError, AppResult};

use super::content::ConvertedContent;
use super::wxr::{map_post_type, map_status, mapped_status_to_post_status};
use super::{WxrItem, WxrTerm};

/// Resultado de persistir un único ítem.
#[derive(Debug, Clone)]
pub enum PersistOutcome {
    /// Fila creada.
    Created(Box<crate::content::Post>),
    /// Ya existía un post con el mismo `external_id` (idempotente).
    AlreadyImported {
        external_id: String,
        post_id: String,
    },
    /// Omitido sin modificar la BD (colisión de slug, estado no importable, etc.).
    Skipped { external_id: String, reason: String },
}

/// Resumen de un lote importado.
#[derive(Debug, Clone, Default)]
pub struct BatchReport {
    pub created: usize,
    pub already_imported: usize,
    pub skipped: Vec<SkippedItem>,
    /// Medios nuevos almacenados (filas creadas en `media_files`).
    pub media_imported: usize,
    /// Medios omitidos por deduplicación (`sha256` ya presente) o rechazo.
    pub media_skipped: usize,
    /// Avisos de adjuntos ausentes en disco o no resueltos. Su longitud es
    /// el contador de ausentes; el post asociado se importa igualmente.
    pub media_missing: Vec<super::media::MissingMedia>,
    /// Términos nuevos creados en `terms` (los reutilizados por slug no cuentan).
    pub terms_created: usize,
    /// Redirecciones 301 nuevas insertadas en `redirects`.
    pub redirects_created: usize,
    /// Errores por ítem (conversión de contenido, slug inválido, ...). Un
    /// error de ítem nunca aborta el resto del lote.
    pub errors: Vec<ItemError>,
}

/// Ítem omitido con motivo.
#[derive(Debug, Clone)]
pub struct SkippedItem {
    pub external_id: String,
    pub reason: String,
}

/// Error aislado de un único ítem (no aborta la importación del resto).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemError {
    /// `external_id` (`wp:<post_id>`) del ítem con error.
    pub external_id: String,
    /// Descripción del error.
    pub reason: String,
}

fn now_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn external_id_for(item: &WxrItem) -> String {
    format!("wp:{}", item.post_id.trim())
}

/// Contadores laterales de un post creado (términos y redirección).
#[derive(Debug, Clone, Copy, Default)]
struct SideEffects {
    terms_created: usize,
    redirect_created: bool,
}

/// Mapea una taxonomía WP a la de skribo (`category`→`category`, `post_tag`→`tag`).
/// Cualquier otra taxonomía devuelve `None` y el término se ignora.
fn map_taxonomy(wp_taxonomy: &str) -> Option<&'static str> {
    match wp_taxonomy.trim().to_ascii_lowercase().as_str() {
        "category" => Some("category"),
        "post_tag" => Some("tag"),
        _ => None,
    }
}

/// Resuelve el slug skribo de un término: el `nicename` del WXR o, si falta,
/// el nombre normalizado. Devuelve `None` si no es un slug válido (el término
/// se omite sin abortar la importación del post).
fn skribo_term_slug(term: &WxrTerm) -> Option<String> {
    let candidate = if term.slug.trim().is_empty() {
        term.name.trim()
    } else {
        term.slug.trim()
    };
    normalize_and_validate_slug(candidate).ok()
}

/// Ruta de un permalink WordPress: path sin host/query/fragmento, normalizada
/// con barra final cuando aplica (invariante público de skribo).
fn permalink_path(link: &str) -> Option<String> {
    let trimmed = link.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = if let Ok(url) = url::Url::parse(trimmed) {
        url.path().to_string()
    } else if trimmed.starts_with('/') {
        let end = trimmed.find(['?', '#']).unwrap_or(trimmed.len());
        trimmed[..end].to_string()
    } else {
        return None;
    };
    if path.is_empty() {
        None
    } else {
        Some(ensure_trailing_slash(&path))
    }
}

/// Añade barra final salvo raíz o último segmento con extensión (fichero).
fn ensure_trailing_slash(path: &str) -> String {
    if path == "/" || path.ends_with('/') {
        return path.to_string();
    }
    let last = path.rsplit('/').next().unwrap_or(path);
    if last.contains('.') {
        path.to_string()
    } else {
        format!("{path}/")
    }
}

/// Busca un término por slug (único global en `terms`); lo crea si falta y
/// devuelve `(id, creado)`. Si ya existe se reutiliza tal cual, aunque su
/// taxonomía difiera de la importada.
async fn ensure_term(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    taxonomy: &str,
    slug: &str,
    name: &str,
) -> AppResult<(String, bool)> {
    let existing = sqlx::query("SELECT id FROM terms WHERE slug = ?")
        .bind(slug)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::Database)?;
    if let Some(row) = existing {
        return Ok((row.try_get::<String, _>("id").unwrap_or_default(), false));
    }
    let id = uuid::Uuid::now_v7().to_string();
    let now = now_utc();
    let result = sqlx::query(
        "INSERT INTO terms (id, slug, name, taxonomy, description, parent_id, created_at, updated_at) \
         VALUES (?, ?, ?, ?, NULL, NULL, ?, ?)",
    )
    .bind(&id)
    .bind(slug)
    .bind(name)
    .bind(taxonomy)
    .bind(&now)
    .bind(&now)
    .execute(&mut **tx)
    .await
    .map_err(AppError::Database)?;
    if result.rows_affected() == 1 {
        Ok((id, true))
    } else {
        // Carrera improbable dentro de la tx: releer por slug.
        let row = sqlx::query("SELECT id FROM terms WHERE slug = ?")
            .bind(slug)
            .fetch_optional(&mut **tx)
            .await
            .map_err(AppError::Database)?;
        match row {
            Some(r) => Ok((r.try_get::<String, _>("id").unwrap_or_default(), false)),
            None => Err(AppError::Internal(format!(
                "no se pudo crear el término {slug}"
            ))),
        }
    }
}

/// Importa los términos de un ítem y crea las relaciones `post_terms`.
/// Devuelve cuántos términos nuevos se crearon.
async fn import_terms(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    post_id: &str,
    terms: &[WxrTerm],
) -> AppResult<usize> {
    let mut created = 0usize;
    for term in terms {
        let Some(taxonomy) = map_taxonomy(&term.taxonomy) else {
            continue;
        };
        let Some(slug) = skribo_term_slug(term) else {
            continue;
        };
        let name = if term.name.trim().is_empty() {
            slug.clone()
        } else {
            term.name.trim().to_string()
        };
        let (term_id, was_created) = ensure_term(tx, taxonomy, &slug, &name).await?;
        if was_created {
            created += 1;
        }
        sqlx::query("INSERT OR IGNORE INTO post_terms (post_id, term_id) VALUES (?, ?)")
            .bind(post_id)
            .bind(&term_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::Database)?;
    }
    Ok(created)
}

/// Inserta la redirección 301 permalink WP → ruta canónica de skribo cuando
/// difieren. Devuelve `true` solo si se insertó una fila nueva (una fila
/// preexistente para el mismo `from_path` se conserva intacta).
async fn import_redirect(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    item: &WxrItem,
    post: &crate::content::Post,
) -> AppResult<bool> {
    let Some(from_path) = permalink_path(&item.link) else {
        return Ok(false);
    };
    // Ruta pública canónica: reutiliza el builder de URLs del front público.
    let to_path = crate::public::handlers::post_url(post, None);
    if from_path == to_path {
        return Ok(false);
    }
    let id = uuid::Uuid::now_v7().to_string();
    let now = now_utc();
    let result = sqlx::query(
        "INSERT OR IGNORE INTO redirects (id, from_path, to_path, status_code, created_at, updated_at) \
         VALUES (?, ?, ?, 301, ?, ?)",
    )
    .bind(&id)
    .bind(&from_path)
    .bind(&to_path)
    .bind(&now)
    .bind(&now)
    .execute(&mut **tx)
    .await
    .map_err(AppError::Database)?;
    Ok(result.rows_affected() == 1)
}

fn normalize_imported_slug(raw: &str, external_id: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!(
            "slug vacío para {external_id}"
        )));
    }
    normalize_and_validate_slug(trimmed)
}

fn normalize_post_date(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn row_to_post(row: &sqlx::sqlite::SqliteRow) -> crate::content::Post {
    crate::content::Post {
        id: row.try_get("id").unwrap_or_default(),
        slug: row.try_get("slug").unwrap_or_default(),
        post_type: row.try_get("post_type").unwrap_or_default(),
        title: row.try_get("title").unwrap_or_default(),
        summary: row.try_get("summary").ok().flatten(),
        content_md: row.try_get("content_md").unwrap_or_default(),
        content_html: row.try_get("content_html").unwrap_or_default(),
        status: row.try_get("status").unwrap_or_default(),
        visibility: row.try_get("visibility").unwrap_or_default(),
        password_hash: row.try_get("password_hash").ok().flatten(),
        published_at: row.try_get("published_at").ok().flatten(),
        created_at: row.try_get("created_at").unwrap_or_default(),
        updated_at: row.try_get("updated_at").unwrap_or_default(),
        tutorial_id: row.try_get("tutorial_id").ok().flatten(),
        featured_media_id: row.try_get("featured_media_id").ok().flatten(),
        external_id: row.try_get("external_id").ok().flatten(),
        chapter_order: row.try_get("chapter_order").unwrap_or(0),

        // SEO fields
        meta_title: row.try_get("meta_title").ok().flatten(),
        meta_description: row.try_get("meta_description").ok().flatten(),
        canonical_url: row.try_get("canonical_url").ok().flatten(),
        og_title: row.try_get("og_title").ok().flatten(),
        og_description: row.try_get("og_description").ok().flatten(),
        og_image_id: row.try_get("og_image_id").ok().flatten(),
        robots_noindex: row.try_get("robots_noindex").unwrap_or(0),
        focus_keyword: row.try_get("focus_keyword").ok().flatten(),
        template_name: row.try_get("template_name").ok().flatten(),
    }
}

const POST_COLUMNS: &str = "id, slug, post_type, title, summary, content_md, content_html, status, visibility, password_hash, published_at, created_at, updated_at, tutorial_id, featured_media_id, chapter_order, external_id, meta_title, meta_description, canonical_url, og_title, og_description, og_image_id, robots_noindex, focus_keyword, template_name";

async fn find_by_external_id(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    external_id: &str,
) -> AppResult<Option<String>> {
    let row = sqlx::query("SELECT id FROM posts WHERE external_id = ?")
        .bind(external_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::Database)?;
    Ok(row.map(|r| r.try_get::<String, _>("id").unwrap_or_default()))
}

async fn find_by_type_and_slug(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    post_type: &str,
    slug: &str,
) -> AppResult<Option<(String, Option<String>)>> {
    let row = sqlx::query("SELECT id, external_id FROM posts WHERE post_type = ? AND slug = ?")
        .bind(post_type)
        .bind(slug)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::Database)?;
    Ok(row.map(|r| {
        (
            r.try_get::<String, _>("id").unwrap_or_default(),
            r.try_get::<Option<String>, _>("external_id").ok().flatten(),
        )
    }))
}

/// Datos derivados para insertar un post importado (evita listas largas).
struct InsertPostData<'a> {
    post_type: PostType,
    status: PostStatus,
    slug: &'a str,
    external_id: &'a str,
    featured_media_id: Option<&'a str>,
}

async fn insert_post(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    item: &WxrItem,
    converted: &ConvertedContent,
    data: InsertPostData<'_>,
) -> AppResult<crate::content::Post> {
    let id = uuid::Uuid::now_v7().to_string();
    let now = now_utc();
    let published_at = if data.status == PostStatus::Published {
        normalize_post_date(&item.post_date).or_else(|| Some(now.clone()))
    } else {
        None
    };

    // `template_name` se incluye explícitamente como NULL: el import WXR no
    // transporta plantilla de detalle (comportamiento idéntico al anterior).
    sqlx::query(
        "INSERT INTO posts (id, slug, post_type, title, summary, content_md, content_html, status, visibility, password_hash, published_at, created_at, updated_at, tutorial_id, featured_media_id, chapter_order, external_id, template_name) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'public', NULL, ?, ?, ?, NULL, ?, 0, ?, NULL)",
    )
    .bind(&id)
    .bind(data.slug)
    .bind(data.post_type.as_str())
    .bind(&item.title)
    .bind(None::<String>)
    .bind(&converted.content_md)
    .bind(&converted.content_html)
    .bind(data.status.as_str())
    .bind(&published_at)
    .bind(&now)
    .bind(&now)
    .bind(data.featured_media_id)
    .bind(data.external_id)
    .execute(&mut **tx)
    .await
    .map_err(AppError::Database)?;

    let sql = format!("SELECT {POST_COLUMNS} FROM posts WHERE id = ?");
    let row = sqlx::query(&sql)
        .bind(&id)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::Database)?;
    Ok(row_to_post(&row))
}

/// Persiste un ítem WXR dentro de una transacción abierta.
///
/// No hace commit ni rollback: el llamador controla la transacción (esto
/// permite componer lotes atómicos).
pub async fn persist_post_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    item: &WxrItem,
    converted: &ConvertedContent,
    custom_map: &HashMap<String, String>,
) -> AppResult<PersistOutcome> {
    persist_post_tx_with_featured(tx, item, converted, custom_map, None).await
}

/// Variante de [`persist_post_tx`] que permite fijar `featured_media_id`.
pub async fn persist_post_tx_with_featured(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    item: &WxrItem,
    converted: &ConvertedContent,
    custom_map: &HashMap<String, String>,
    featured_media_id: Option<String>,
) -> AppResult<PersistOutcome> {
    let (outcome, _side) =
        persist_post_tx_impl(tx, item, converted, custom_map, featured_media_id).await?;
    Ok(outcome)
}

/// Variante pública usada por el orquestador: devuelve `(outcome,
/// terms_created, redirect_created)`.
pub async fn persist_post_tx_impl_public(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    item: &WxrItem,
    converted: &ConvertedContent,
    custom_map: &HashMap<String, String>,
    featured_media_id: Option<String>,
) -> AppResult<(PersistOutcome, usize, bool)> {
    let (outcome, side) =
        persist_post_tx_impl(tx, item, converted, custom_map, featured_media_id).await?;
    Ok((outcome, side.terms_created, side.redirect_created))
}

async fn persist_post_tx_impl(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    item: &WxrItem,
    converted: &ConvertedContent,
    custom_map: &HashMap<String, String>,
    featured_media_id: Option<String>,
) -> AppResult<(PersistOutcome, SideEffects)> {
    let external_id = external_id_for(item);

    let mapped = map_status(&item.status);
    let Some(status) = mapped_status_to_post_status(mapped) else {
        return Ok((
            PersistOutcome::Skipped {
                external_id,
                reason: format!("estado de WordPress omitido: {}", item.status),
            },
            SideEffects::default(),
        ));
    };

    let post_type = map_post_type(&item.post_type, custom_map);
    let slug = normalize_imported_slug(&item.slug, &external_id)?;

    if let Some(existing_id) = find_by_external_id(tx, &external_id).await? {
        return Ok((
            PersistOutcome::AlreadyImported {
                external_id,
                post_id: existing_id,
            },
            SideEffects::default(),
        ));
    }

    if let Some((_existing_id, existing_external)) =
        find_by_type_and_slug(tx, post_type.as_str(), &slug).await?
    {
        let existing_external = existing_external.unwrap_or_else(|| "<none>".to_string());
        return Ok((
            PersistOutcome::Skipped {
                external_id,
                reason: format!(
                    "colisión de slug ({}, {}) con otro post (external_id existente: {})",
                    post_type.as_str(),
                    slug,
                    existing_external
                ),
            },
            SideEffects::default(),
        ));
    }

    let post = insert_post(
        tx,
        item,
        converted,
        InsertPostData {
            post_type,
            status,
            slug: &slug,
            external_id: &external_id,
            featured_media_id: featured_media_id.as_deref(),
        },
    )
    .await?;

    // Grupos 7-8: términos y redirección en la misma transacción que el post.
    let terms_created = import_terms(tx, &post.id, &item.terms).await?;
    let redirect_created = import_redirect(tx, item, &post).await?;

    Ok((
        PersistOutcome::Created(Box::new(post)),
        SideEffects {
            terms_created,
            redirect_created,
        },
    ))
}

/// Persiste un ítem WXR de forma idempotente (transacción propia, autocommit).
pub async fn persist_post(
    pool: &SqlitePool,
    item: &WxrItem,
    converted: &ConvertedContent,
    custom_map: &HashMap<String, String>,
) -> AppResult<PersistOutcome> {
    let mut tx = pool.begin().await.map_err(AppError::Database)?;
    let outcome = persist_post_tx(&mut tx, item, converted, custom_map).await?;
    tx.commit().await.map_err(AppError::Database)?;
    Ok(outcome)
}

fn report_from_import(r: super::run::ImportReport) -> BatchReport {
    BatchReport {
        created: r.posts_imported,
        already_imported: r.posts_already_imported,
        skipped: r.skipped,
        media_imported: r.media_imported,
        media_skipped: r.media_skipped,
        media_missing: r.media_missing,
        terms_created: r.terms_created,
        redirects_created: r.redirects_created,
        errors: r.errors,
    }
}

/// Persiste un lote de ítems WXR delegando en el núcleo canónico
/// [`super::run::import_items`].
///
/// Los errores por ítem (conversión, slug inválido, etc.) se registran en
/// el reporte y NO abortan el resto del lote. Los omitidos por reglas de
/// negocio (idempotencia/colisión/estado) también se registran.
pub async fn persist_posts_batch(
    db: &crate::db::Database,
    items: &[WxrItem],
    custom_map: &HashMap<String, String>,
) -> AppResult<BatchReport> {
    let report = super::run::import_items(db, items.iter().cloned(), custom_map, None, false)
        .await
        .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(report_from_import(report))
}

/// Persiste un lote importando también los medios adjuntos, delegando en el
/// núcleo canónico [`super::run::import_items`].
///
/// Un adjunto ausente genera un aviso en [`BatchReport::media_missing`], nunca
/// aborta el lote. Un error por ítem tampoco aborta el resto.
pub async fn persist_posts_batch_with_media(
    db: &crate::db::Database,
    items: &[WxrItem],
    custom_map: &HashMap<String, String>,
    media_config: &super::media::MediaImportConfig,
) -> AppResult<BatchReport> {
    let report = super::run::import_items(
        db,
        items.iter().cloned(),
        custom_map,
        Some(media_config),
        false,
    )
    .await
    .map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(report_from_import(report))
}
