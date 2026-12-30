//! Persistencia idempotente de ítems WXR al Modelo B (series/episodes/pages).
//!
//! Reglas:
//! - Idempotencia por `(series_id, slug)` para episodios y por `slug` para
//!   páginas: si ya existe, se omite (`AlreadyImported`).
//! - Escritura transaccional por lotes en el `write_pool`.
//! - Términos (`category`/`post_tag`) reutilizados por slug y redirecciones
//!   301 desde el permalink WP a la ruta canónica de skribo. Ambas se crean
//!   dentro de la misma transacción que el ítem; una fila `redirects`
//!   preexistente nunca se sobrescribe.

use std::collections::HashMap;

use sqlx::{Row, SqlitePool};

use crate::error::{AppError, AppResult};
use crate::models::page::PageStatus;
use crate::models::series::{SeriesStatus, SeriesType};
use crate::models::EpisodeStatus;

use super::content::ConvertedContent;
use super::{WxrComment, WxrItem, WxrTerm};

/// Resultado de persistir un único ítem WXR al Modelo B.
#[derive(Debug, Clone)]
pub enum PersistOutcome {
    /// Fila creada en `series`/`episodes`/`pages`/`media_files`.
    Created {
        kind: PersistedKind,
        id: i64,
        external_id: String,
    },
    /// Ya existía la fila destino para este `external_id` (idempotente).
    AlreadyImported { external_id: String, id: i64 },
    /// Omitido sin modificar la BD (colisión de slug, estado no importable, etc.).
    Skipped { external_id: String, reason: String },
}

/// Kind de fila persistida para un ítem WXR tras mapear al Modelo B.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersistedKind {
    SeriesEpisode,
    /// Serie (contenedor) creada por un ítem `tutorial`; sin episodio propio.
    Series,
    Page,
    Media,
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
    /// Avisos de adjuntos ausentes en disco o no resueltos.
    pub media_missing: Vec<super::media::MissingMedia>,
    /// Términos nuevos creados en `terms` (los reutilizados por slug no cuentan).
    pub terms_created: usize,
    /// Redirecciones 301 nuevas insertadas en `redirects`.
    pub redirects_created: usize,
    /// Comments nuevos insertados en `comments`.
    pub comments_created: usize,
    /// Comments omitidos (trash `post-trashed` o ya existentes: idempotencia).
    pub comments_skipped: usize,
    /// Errores por comment (episode_id sin resolver, insert falló, ...).
    pub comments_errors: Vec<ItemError>,
    /// Errores por ítem (conversión de contenido, slug inválido, ...).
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

/// Contadores laterales de un ítem creado (términos y redirección).
#[derive(Debug, Clone, Copy, Default)]
struct SideEffects {
    terms_created: usize,
    redirect_created: bool,
}

/// Mapea una taxonomía WP a la de skribo (`category`→`category`, `post_tag`→`tag`).
fn map_taxonomy(wp_taxonomy: &str) -> Option<&'static str> {
    match wp_taxonomy.trim().to_ascii_lowercase().as_str() {
        "category" => Some("category"),
        "post_tag" => Some("tag"),
        _ => None,
    }
}

/// Resuelve el slug skribo de un término.
fn skribo_term_slug(term: &WxrTerm) -> Option<String> {
    let candidate = if term.slug.trim().is_empty() {
        term.name.trim()
    } else {
        term.slug.trim()
    };
    let slug = candidate.to_lowercase();
    if slug.is_empty() {
        return None;
    }
    // Validación simple: solo minúsculas, dígitos y guiones.
    for ch in slug.chars() {
        if !ch.is_ascii_lowercase() && !ch.is_ascii_digit() && ch != '-' {
            return None;
        }
    }
    Some(slug)
}

/// Ruta de un permalink WordPress: path sin host/query/fragmento.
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

/// Añade barra final salvo raíz o último segmento con extensión.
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

/// Busca un término por slug; lo crea si falta y devuelve `(id, creado)`.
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

/// Importa los términos de un ítem y crea las relaciones `episode_terms`.
async fn import_terms(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    episode_id: i64,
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
        sqlx::query("INSERT OR IGNORE INTO episode_terms (episode_id, term_id) VALUES (?, ?)")
            .bind(episode_id)
            .bind(&term_id)
            .execute(&mut **tx)
            .await
            .map_err(AppError::Database)?;
    }
    Ok(created)
}

/// Inserta la redirección 301 permalink WP → ruta canónica de skribo.
async fn import_redirect(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    item: &WxrItem,
    canonical_path: &str,
) -> AppResult<bool> {
    let Some(from_path) = permalink_path(&item.link) else {
        return Ok(false);
    };
    // La raíz (from_path == "/") no puede generad un redirect: rompe la home.
    // Ocurre con links con query tipo `?page_id=3` (permalink simple WP).
    if from_path == "/" {
        return Ok(false);
    }
    let to_path = canonical_path.to_string();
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

/// Normaliza y valida un slug.
///
/// Acepta `_` del WordPress (lo convierte a `-`) antes de validar, para soportar
/// slugs reales como `docker-pro-como-optimizar-gitea-y-stalwart-con-depends_on-y-healthchecks`.
/// Colapsa guiones repetidos. La validación final es estrict: solo minúsculas ASCII,
/// dígitos y guiones (sin `_`).
fn normalize_imported_slug(raw: &str, external_id: &str) -> AppResult<String> {
    let trimmed = raw.trim().to_lowercase();
    if trimmed.is_empty() {
        return Err(AppError::Validation(format!(
            "slug vacío para {external_id}"
        )));
    }
    // Sanimizos `_` → `-` (WordPress usa `_` en slugs reales).
    let sanitized = trimmed.replace('_', "-");
    // Colapsar guiones repetidos (ej. "a___b" → "a-b").
    let collapsed = collapse_hyphons(&sanitized);

    // Validación: solo minúsculas ASCII, dígitos y guiones.
    for ch in collapsed.chars() {
        if !ch.is_ascii_lowercase() && !ch.is_ascii_digit() && ch != '-' {
            return Err(AppError::Validation(format!(
                "slug inválido para {external_id}: {collapsed}"
            )));
        }
    }
    Ok(collapsed)
}

/// Colapsa guiones repetidos salvo un único guión (`--` → `-`, `---` → `-`).
fn collapse_hyphons(s: &str) -> String {
    let mut result = Vec::new();
    let mut last_was_hypon = false;
    for ch in s.chars() {
        if ch == '-' {
            if !last_was_hypon {
                result.push(ch);
                last_was_hypon = true;
            }
        } else {
            result.push(ch);
            last_was_hypon = false;
        }
    }
    String::from_iter(result)
}

/// Obtains o crea una serie por slug+type. Devuelve el `series_id`.
async fn ensure_series(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    slug: &str,
    series_type: SeriesType,
    title: &str,
) -> AppResult<i64> {
    let row = sqlx::query("SELECT id FROM series WHERE slug = ?")
        .bind(slug)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::Database)?;
    if let Some(r) = row {
        return Ok(r.try_get::<i64, _>("id").unwrap_or(0));
    }
    let now = now_utc();
    let result = sqlx::query(
        "INSERT INTO series (slug, type, title, status, default_season, sort_order, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(slug)
    .bind(series_type.to_string().as_str())
    .bind(title)
    .bind(SeriesStatus::Published.to_string().as_str())
    .bind(1) // default_season
    .bind(0) // sort_order
    .bind(&now)
    .bind(&now)
    .execute(&mut **tx)
    .await
    .map_err(AppError::Database)?;
    if result.rows_affected() == 1 {
        // Devolvemos el id de la serie que acabamos de crear.
        let row = sqlx::query("SELECT id FROM series WHERE slug = ?")
            .bind(slug)
            .fetch_one(&mut **tx)
            .await
            .map_err(AppError::Database)?;
        return Ok(row.try_get::<i64, _>("id").unwrap_or(0));
    }
    // Carrera improbable: la serie ya existe (otro hilo la creó).
    let row = sqlx::query("SELECT id FROM series WHERE slug = ?")
        .bind(slug)
        .fetch_one(&mut **tx)
        .await
        .map_err(AppError::Database)?;
    Ok(row.try_get::<i64, _>("id").unwrap_or(0))
}

/// Persiste un ítem WXR dentro de una transacción abierta.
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
    let parent_series: HashMap<String, String> = HashMap::new();
    let (outcome, _side) = persist_post_tx_impl(
        tx,
        item,
        converted,
        custom_map,
        featured_media_id,
        None,
        &parent_series,
    )
    .await?;
    Ok(outcome)
}

/// Variante pública usada por el orquestador: devuelve `(outcome,
/// terms_created, redirect_created)`.
///
/// `parent_series` mapea `wp:post_id` (del padre) al slug de serie del padre,
/// para resolver los `chapter` a la serie de su tutorial.
pub async fn persist_post_tx_impl_public(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    item: &WxrItem,
    converted: &ConvertedContent,
    custom_map: &HashMap<String, String>,
    featured_media_id: Option<String>,
    featured_image_url: Option<&str>,
    parent_series: &HashMap<String, String>,
) -> AppResult<(PersistOutcome, usize, bool)> {
    let (outcome, side) = persist_post_tx_impl(
        tx,
        item,
        converted,
        custom_map,
        featured_media_id,
        featured_image_url,
        parent_series,
    )
    .await?;
    Ok((outcome, side.terms_created, side.redirect_created))
}

async fn persist_post_tx_impl(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    item: &WxrItem,
    converted: &ConvertedContent,
    custom_map: &HashMap<String, String>,
    _featured_media_id: Option<String>,
    featured_image_url: Option<&str>,
    parent_series: &HashMap<String, String>,
) -> AppResult<(PersistOutcome, SideEffects)> {
    let ext_id = external_id_for(item);
    let target = super::map_wxr_item_for_model_b(item, custom_map);

    match target {
        super::ImportTarget::Skip { ref reason } => Ok((
            PersistOutcome::Skipped {
                external_id: ext_id.clone(),
                reason: reason.clone(),
            },
            SideEffects::default(),
        )),

        super::ImportTarget::Media => {
            // Los medios se gestionan por la capa de media (import.rs), no aquí.
            // Si se llega aquí, lo registramos como skip.
            Ok((
                PersistOutcome::Skipped {
                    external_id: ext_id.clone(),
                    reason: "media se gestiona por la capa de medios".to_string(),
                },
                SideEffects::default(),
            ))
        }

        super::ImportTarget::Page => {
            let slug = normalize_imported_slug(&item.slug, &ext_id)?;
            let status = match item.status.trim().to_lowercase().as_str() {
                "publish" => PageStatus::Published,
                _ => PageStatus::Draft,
            };

            // Idempotencia: si ya existe la página por slug, la omitimos.
            let existing = sqlx::query("SELECT id FROM pages WHERE slug = ?")
                .bind(&slug)
                .fetch_optional(&mut **tx)
                .await
                .map_err(AppError::Database)?;
            if let Some(row) = existing {
                return Ok((
                    PersistOutcome::AlreadyImported {
                        external_id: ext_id.clone(),
                        id: row.try_get::<i64, _>("id").unwrap_or(0),
                    },
                    SideEffects::default(),
                ));
            }

            let now = now_utc();
            let result = sqlx::query(
                "INSERT INTO pages (slug, title, content_md, content_html, \
                 status, template, created_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(&slug)
            .bind(&item.title)
            .bind(&converted.content_md)
            .bind(&converted.content_html)
            .bind(if status == PageStatus::Published {
                "published"
            } else {
                "draft"
            })
            .bind("page.html.j2")
            .bind(&now)
            .bind(&now)
            .execute(&mut **tx)
            .await
            .map_err(AppError::Database)?;

            if result.rows_affected() != 1 {
                return Err(AppError::Internal("no se pudo crear la página".to_string()));
            }

            let page_id = sqlx::query("SELECT id FROM pages WHERE slug = ?")
                .bind(&slug)
                .fetch_one(&mut **tx)
                .await
                .map_err(AppError::Database)?
                .try_get::<i64, _>("id")
                .unwrap_or(0);

            // Redirect: permalink WP → /{slug}/
            let redirect_created = import_redirect(tx, item, &format!("/{slug}/")).await?;

            Ok((
                PersistOutcome::Created {
                    kind: PersistedKind::Page,
                    id: page_id,
                    external_id: ext_id,
                },
                SideEffects {
                    terms_created: 0,
                    redirect_created,
                },
            ))
        }

        super::ImportTarget::Episode {
            series_slug,
            series_type,
            series_title,
        } => {
            // Un `tutorial` define su serie (contenedor, type `show`) pero NO
            // se inserta como episodio: los episodios de esa serie son sus
            // `chapter` hijos.
            let effective_post_type = custom_map
                .get(&item.post_type)
                .map(|v| v.trim().to_lowercase())
                .unwrap_or_else(|| item.post_type.trim().to_lowercase());
            if effective_post_type == "tutorial" && !series_slug.is_empty() {
                let series_title = series_title.unwrap_or_else(|| series_slug.clone());
                // Ver si la serie ya existe pa' abras; no la cria otra vez.
                let existing_series = sqlx::query("SELECT id FROM series WHERE slug = ?")
                    .bind(&series_slug)
                    .fetch_optional(&mut **tx)
                    .await
                    .map_err(AppError::Database)?;
                if let Some(row) = existing_series {
                    return Ok((
                        PersistOutcome::AlreadyImported {
                            external_id: ext_id.clone(),
                            id: row.try_get::<i64, _>("id").unwrap_or(0),
                        },
                        SideEffects::default(),
                    ));
                }
                let series_id = ensure_series(tx, &series_slug, series_type, &series_title).await?;
                return Ok((
                    PersistOutcome::Created {
                        kind: PersistedKind::Series,
                        id: series_id,
                        external_id: ext_id,
                    },
                    SideEffects::default(),
                ));
            }

            let slug = normalize_imported_slug(&item.slug, &ext_id)?;

            // Resolvemos el slug de la serie. Para un `chapter`/`capitulo` el
            // mapeo deja `series_slug` vacío: la serie es la del tutorial padre,
            // que se identifica por el lote resolver (post_parent, postmeta
            // tutorial-id, o link).
            let effective_series_slug = if series_slug.is_empty() {
                // Resolver jerarquía `capitulo → tutorial`.
                if effective_post_type == "capitulo" || effective_post_type == "chapter" {
                    let tutorial_id = super::resolve_capitulo_parent(item, parent_series);
                    match tutorial_id {
                        Some(tid) => {
                            // El mapa `parent_series` mapea post_id → slug; se
                            // extrae el slug del tutorial por el post_id resuelto.
                            parent_series
                                .get(&tid)
                                .cloned()
                                // Si sin slug (caso improbable), fallback a serie propia.
                                .unwrap_or_else(|| slug.clone())
                        }
                        None => {
                            // Sin forma de resolver el tutorial padre: se omite.
                            return Ok((
                                PersistOutcome::Skipped {
                                    external_id: ext_id.clone(),
                                    reason: "capitulo sin tutorial padre".to_string(),
                                },
                                SideEffects::default(),
                            ));
                        }
                    }
                } else {
                    // Otro tipo sin serie explícito: fallback a serie propia.
                    slug.clone()
                }
            } else {
                series_slug.clone()
            };

            let effective_title = series_title.unwrap_or_else(|| {
                if effective_series_slug.is_empty() {
                    item.title.clone()
                } else {
                    effective_series_slug.clone()
                }
            });

            // Ensure la serie existe.
            let series_id =
                ensure_series(tx, &effective_series_slug, series_type, &effective_title).await?;

            // Idempotencia: si ya existe el episodio (series_id, slug), omitimos.
            let existing = sqlx::query("SELECT id FROM episodes WHERE series_id = ? AND slug = ?")
                .bind(series_id)
                .bind(&slug)
                .fetch_optional(&mut **tx)
                .await
                .map_err(AppError::Database)?;
            if let Some(row) = existing {
                return Ok((
                    PersistOutcome::AlreadyImported {
                        external_id: ext_id.clone(),
                        id: row.try_get::<i64, _>("id").unwrap_or(0),
                    },
                    SideEffects::default(),
                ));
            }

            // Determinamos el status del episodio.
            let episode_status = match super::map_wxr_status_to_model_b(&item.status) {
                Ok(s) => s,
                Err(_) => {
                    return Ok((
                        PersistOutcome::Skipped {
                            external_id: ext_id.clone(),
                            reason: "estado no se importa".to_string(),
                        },
                        SideEffects::default(),
                    ));
                }
            };

            // Determinamos number y season.
            let (number, season) = if item.post_type.trim().to_lowercase() == "podcast" {
                // Podcast: number y season vienen de los metas.
                // Si number no existe o es <= 0, usamos next_number (MAX + 1) de la serie.
                let num = item
                    .meta("number")
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .filter(|v| *v > 0)
                    .unwrap_or({
                        // Fallback: next_number de la serie.
                        // Nota: el query se ejecuta abajo; esto es solo un placeholder
                        // que se recalcula tras verificar si number > 0.
                        -1
                    });

                let num_final = if num > 0 {
                    num
                } else {
                    // Calculamos next_number de la serie.
                    let next = sqlx::query_scalar::<_, i32>(
                        "SELECT COALESCE(MAX(number), 0) + 1 FROM episodes WHERE series_id = ?",
                    )
                    .bind(series_id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(AppError::Database)?;
                    next
                };

                let seas = item
                    .meta("season")
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .map(|v| v as i16)
                    .unwrap_or(1);
                (num_final, seas)
            } else if item.post_type.trim().to_lowercase() == "chapter"
                && item
                    .menu_order
                    .as_deref()
                    .map(|s| !s.trim().is_empty())
                    .unwrap_or(false)
            {
                // Capítulos: number = menu_order (solo para chapter y si > 0).
                let num = item
                    .menu_order
                    .as_ref()
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(0);
                if num > 0 {
                    (num, 1_i16)
                } else {
                    // Fallback: number = next_number de la serie si menu_order <= 0.
                    let num = sqlx::query_scalar::<_, i32>(
                        "SELECT COALESCE(MAX(number), 0) + 1 FROM episodes WHERE series_id = ?",
                    )
                    .bind(series_id)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(AppError::Database)?;
                    (num, 1_i16)
                }
            } else {
                // Por defecto: next_number de la serie.
                let num = sqlx::query_scalar::<_, i32>(
                    "SELECT COALESCE(MAX(number), 0) + 1 FROM episodes WHERE series_id = ?",
                )
                .bind(series_id)
                .fetch_one(&mut **tx)
                .await
                .map_err(AppError::Database)?;
                (num, 1_i16)
            };

            // Construimos el EpisodeMeta.
            let meta = if item.post_type.trim().to_lowercase() == "podcast" {
                super::wxr::map_podcast_episode_meta(item)
            } else {
                super::wxr::map_show_episode_meta(item)
            };

            let meta_json = serde_json::to_string(&meta).unwrap_or_else(|_| {
                r#"{"audio":null,"video":null,"software":null,"gist_id":null,"toc":[],"custom":{}}"#
                    .to_string()
            });

            let now = now_utc();
            let published_at = if episode_status == EpisodeStatus::Published {
                Some(&item.post_date)
            } else {
                None
            };

            let sort_order = if item
                .menu_order
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false)
            {
                item.menu_order
                    .as_ref()
                    .and_then(|s| s.trim().parse::<i32>().ok())
                    .unwrap_or(0)
            } else {
                0
            };

            let result = sqlx::query(
                "INSERT INTO episodes (series_id, number, season, slug, title, \
                 content_md, content_html, status, published_at, meta, sort_order, \
                 featured_image_url, created_at, updated_at) \
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(series_id)
            .bind(number)
            .bind(season)
            .bind(&slug)
            .bind(&item.title)
            .bind(&converted.content_md)
            .bind(&converted.content_html)
            .bind(episode_status.to_string().as_str())
            .bind(published_at.map(|s| s.to_string()))
            .bind(&meta_json)
            .bind(sort_order)
            .bind(featured_image_url)
            .bind(&now)
            .bind(&now)
            .execute(&mut **tx)
            .await
            .map_err(AppError::Database)?;

            if result.rows_affected() != 1 {
                return Err(AppError::Internal(
                    "no se pudo crear el episodio".to_string(),
                ));
            }

            let episode_id =
                sqlx::query("SELECT id FROM episodes WHERE series_id = ? AND slug = ?")
                    .bind(series_id)
                    .bind(&slug)
                    .fetch_one(&mut **tx)
                    .await
                    .map_err(AppError::Database)?
                    .try_get::<i64, _>("id")
                    .unwrap_or(0);

            // Términos → episode_terms.
            let terms_created = import_terms(tx, episode_id, &item.terms).await?;

            // Redirect: permalink WP → /{series_slug}/{episode_slug}/
            let canonical = format!("/{effective_series_slug}/{slug}/");
            let redirect_created = import_redirect(tx, item, &canonical).await?;

            Ok((
                PersistOutcome::Created {
                    kind: PersistedKind::SeriesEpisode,
                    id: episode_id,
                    external_id: ext_id,
                },
                SideEffects {
                    terms_created,
                    redirect_created,
                },
            ))
        }
    }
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

/// Mapea el `<wp:comment_approved>` crudo de WordPress al estado de la tabla
/// `comments`. Devuelve `None` para los estados que se omitan (`post-trashed`).
fn map_comment_status(approved: &str) -> Option<&'static str> {
    match approved.trim() {
        "1" => Some("approved"),
        "0" => Some("pending"),
        "spam" => Some("spam"),
        _ => None, // `post-trashed` (y otros): se omitan.
    }
}

/// Persistencia de los comments de un lote WXR dentro de la transacción.
///
/// `episode_map` mapea el `wp:post_id` del ítem commentado al `episode.id`.
/// Idempotencia: se omite los comments con `episode_id`+`author_name`+`created_at`
/// ya existentes. Devuelve `(created, skipped, errors)`.
pub async fn persist_comments_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    comments: &[WxrComment],
    episode_map: &HashMap<String, i64>,
) -> AppResult<(usize, usize, Vec<ItemError>)> {
    let mut created = 0usize;
    let mut skipped = 0usize;
    let mut errors: Vec<ItemError> = Vec::new();

    for comment in comments {
        // El episode_id del ítem commentado: se resuelve por el mapa.
        let episode_id = episode_map.get(comment.post_id.trim()).cloned();
        let episode_id = match episode_id {
            Some(id) => id,
            None => {
                // Ítem commentado sin episodio del lote (p. ej. skip): se
                // omite el comment con error.
                skipped += 1;
                errors.push(ItemError {
                    external_id: format!("wp:{}", comment.post_id.trim()),
                    reason: "episode_id sin resuelto del comment".to_string(),
                });
                continue;
            }
        };

        // El estado `post-trashed` (y otros no mapeables) se omite.
        let status = match map_comment_status(&comment.status) {
            Some(s) => s,
            None => {
                skipped += 1;
                continue;
            }
        };

        // Idempotencia: si ya existe (episode_id, author_name, created_at), omitimos.
        let existing = sqlx::query(
            "SELECT id FROM comments WHERE episode_id = ? AND author_name = ? \
             AND created_at = ?",
        )
        .bind(episode_id)
        .bind(&comment.author_name)
        .bind(&comment.created_at)
        .fetch_optional(&mut **tx)
        .await
        .map_err(AppError::Database)?;
        if existing.is_some() {
            skipped += 1;
            continue;
        }

        // content_html: se precompila con el pipeline de Markdown (ammonia
        // saneado). El contenido del comment es HTML crudo de WordPress, que se
        // pasa por la sanitización del pipeline.
        let content_html = crate::markdown::render_markdown(&comment.content).html;

        let result = sqlx::query(
            "INSERT INTO comments (episode_id, parent_id, author_name, author_email, \
             author_url, content_md, content_html, status, created_at, updated_at) \
             VALUES (?, NULL, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(episode_id)
        .bind(&comment.author_name)
        .bind(
            comment
                .author_email
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .bind(
            comment
                .author_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .bind(&comment.content)
        .bind(&content_html)
        .bind(status)
        .bind(&comment.created_at)
        .bind(now_utc())
        .execute(&mut **tx)
        .await
        .map_err(AppError::Database)?;

        if result.rows_affected() == 1 {
            created += 1;
        } else {
            skipped += 1;
        }
    }

    Ok((created, skipped, errors))
}

fn report_from_import(r: super::run::ImportReport) -> BatchReport {
    BatchReport {
        created: r.items_imported,
        already_imported: r.items_already_imported,
        skipped: r.skipped,
        media_imported: r.media_imported,
        media_skipped: r.media_skipped,
        media_missing: r.media_missing,
        terms_created: r.terms_created,
        redirects_created: r.redirects_created,
        comments_created: r.comments_created,
        comments_skipped: r.comments_skipped,
        comments_errors: r.comments_errors,
        errors: r.errors,
    }
}

/// Persiste un lote de ítems WXR delegando en el núcleo canónico
/// [`super::run::import_items`].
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

/// Alias de [`persist_posts_batch`]: los comments del lote se insertan dentro
/// de la propia transacción del núcleo (`run::import_items`), así que no hace
/// falta un wrapper distinto; se conserva el nombre para los tests.
pub async fn persist_posts_batch_with_comments(
    db: &crate::db::Database,
    items: &[WxrItem],
    custom_map: &HashMap<String, String>,
) -> AppResult<BatchReport> {
    persist_posts_batch(db, items, custom_map).await
}

/// Persiste un lote importando también los medios adjuntos, delegando en el
/// núcleo canónico [`super::run::import_items`].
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
