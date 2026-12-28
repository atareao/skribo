//! Persistencia de plantillas públicas editables (versiones en BD).
//!
//! Modelo: sin fila en `templates` la plantilla vigente es la embebida
//! (`rust-embed`). Cada publicación inserta una fila en `template_versions`
//! con secuencia `version` por plantilla y actualiza
//! `templates.current_version_id`. Son operables las embebidas y las
//! ad-hoc existentes en BD; cualquier otro nombre → 404.

use serde::Serialize;
use sqlx::{Row, SqlitePool};

use crate::error::{AppError, AppResult};
use crate::public::templates::{embedded_source, is_allowlisted};

fn now_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

/// Nombre de plantilla operable: embebida o ad-hoc existente en BD.
async fn require_known_template(pool: &SqlitePool, name: &str) -> AppResult<()> {
    if is_allowlisted(name) || exists_custom_template(pool, name).await? {
        Ok(())
    } else {
        Err(AppError::NotFound(format!(
            "plantilla no encontrada: {name}"
        )))
    }
}

/// Valida el nombre de una plantilla ad-hoc nueva (regla #73).
fn validate_custom_name(name: &str) -> AppResult<()> {
    if crate::public::templates::is_valid_custom_template_name(name) {
        Ok(())
    } else {
        Err(AppError::Validation(format!(
            "nombre de plantilla inválido: {name} (usa ^[a-z0-9]+(?:[-_][a-z0-9]+)*\\.html$, máx 80 chars)"
        )))
    }
}

/// Resumen de una plantilla para el listado admin.
#[derive(Debug, Clone, Serialize)]
pub struct TemplateSummary {
    pub name: String,
    pub has_override: bool,
    pub current_version: Option<i64>,
    pub updated_at: Option<String>,
    /// `true` cuando el source vigente difiere del embebido.
    pub is_modified: bool,
    /// `true` si es una plantilla embebida (default del sistema).
    pub is_default: bool,
    /// `true` si es una plantilla ad-hoc (no embebida).
    pub is_custom: bool,
    /// `true` si se puede seleccionar como `episodes.template` de un episodio.
    pub selectable: bool,
    /// `true` si se puede seleccionar como `series.template` (landing de serie).
    pub selectable_series: bool,
}

/// Detalle de una plantilla: source vigente + original embebido.
#[derive(Debug, Clone, Serialize)]
pub struct TemplateDetail {
    pub name: String,
    pub source: String,
    pub original_source: String,
    pub current_version: Option<i64>,
    pub updated_at: Option<String>,
    pub is_modified: bool,
    pub is_default: bool,
    pub is_custom: bool,
    pub selectable: bool,
    pub selectable_series: bool,
}

/// Una versión histórica de una plantilla.
#[derive(Debug, Clone, Serialize)]
pub struct TemplateVersion {
    pub id: i64,
    pub template_name: String,
    pub version: i64,
    pub source: String,
    pub note: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

fn row_to_version(row: &sqlx::sqlite::SqliteRow) -> TemplateVersion {
    TemplateVersion {
        id: row.try_get("id").unwrap_or_default(),
        template_name: row.try_get("template_name").unwrap_or_default(),
        version: row.try_get("version").unwrap_or_default(),
        source: row.try_get("source").unwrap_or_default(),
        note: row.try_get("note").ok().flatten(),
        created_by: row.try_get("created_by").ok().flatten(),
        created_at: row.try_get("created_at").unwrap_or_default(),
    }
}

const VERSION_COLUMNS: &str = "id, template_name, version, source, note, created_by, created_at";

/// Overrides vigentes crudos de BD: `(nombre, source)` del `current_version_id`.
/// Incluye fuentes corruptas si las hubiera; la tolerancia (fallback a
/// embebido) la aplica `TemplateStore` al construir el entorno.
pub async fn current_overrides(pool: &SqlitePool) -> AppResult<Vec<(String, String)>> {
    let rows = sqlx::query(
        "SELECT t.name AS name, v.source AS source \
         FROM templates t JOIN template_versions v ON v.id = t.current_version_id \
         ORDER BY t.name",
    )
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            (
                r.try_get::<String, _>("name").unwrap_or_default(),
                r.try_get::<String, _>("source").unwrap_or_default(),
            )
        })
        .collect())
}

/// ¿Existe en BD una plantilla ad-hoc (no embebida) con este nombre?
pub async fn exists_custom_template(pool: &SqlitePool, name: &str) -> AppResult<bool> {
    if is_allowlisted(name) {
        return Ok(false);
    }
    let row = sqlx::query("SELECT 1 AS one FROM templates WHERE name = ? LIMIT 1")
        .bind(name)
        .fetch_optional(pool)
        .await?;
    Ok(row.is_some())
}

fn selectable_flag(name: &str, is_default: bool) -> bool {
    crate::public::templates::is_selectable_template(name) || !is_default
}

fn selectable_series_flag(name: &str, is_default: bool) -> bool {
    crate::public::templates::is_selectable_series_template(name) || !is_default
}

/// Lista las plantillas embebidas + las ad-hoc existentes, con su estado.
///
/// Devuelve `(items, total)` paginado en memoria (el dataset es pequeño:
/// embebidas + ad-hoc). Orden estable global por `name ASC` para que la
/// paginación sea determinista. `limit <= 0` cae a 20; `offset < 0` a 0.
pub async fn list_templates(
    pool: &SqlitePool,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<TemplateSummary>, i64)> {
    let limit = crate::css::clamp_list_limit(limit);
    let offset = offset.max(0);

    let rows = sqlx::query(
        "SELECT t.name AS name, t.updated_at AS updated_at, \
                v.version AS version, v.source AS source \
         FROM templates t JOIN template_versions v ON v.id = t.current_version_id",
    )
    .fetch_all(pool)
    .await?;

    let mut by_name: std::collections::HashMap<String, (i64, String, String)> =
        std::collections::HashMap::new();
    for row in rows {
        let name: String = row.try_get("name").unwrap_or_default();
        let version: i64 = row.try_get("version").unwrap_or_default();
        let source: String = row.try_get("source").unwrap_or_default();
        let updated_at: String = row.try_get("updated_at").unwrap_or_default();
        by_name.insert(name, (version, source, updated_at));
    }

    let mut out = Vec::new();
    for name in crate::public::templates::embedded_template_names() {
        let is_default = true;
        let selectable = selectable_flag(&name, is_default);
        let selectable_series = selectable_series_flag(&name, is_default);
        match by_name.get(&name) {
            Some((version, source, updated_at)) => out.push(TemplateSummary {
                is_modified: embedded_source(&name).as_deref() != Some(source.as_str()),
                name,
                has_override: true,
                current_version: Some(*version),
                updated_at: Some(updated_at.clone()),
                is_default,
                is_custom: false,
                selectable,
                selectable_series,
            }),
            None => out.push(TemplateSummary {
                name,
                has_override: false,
                current_version: None,
                updated_at: None,
                is_modified: false,
                is_default,
                is_custom: false,
                selectable,
                selectable_series,
            }),
        }
    }

    // Ad-hoc: filas en BD cuyo nombre no es embebido.
    let mut customs: Vec<(String, (i64, String, String))> = by_name
        .into_iter()
        .filter(|(name, _)| !is_allowlisted(name))
        .collect();
    customs.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, (version, _source, updated_at)) in customs {
        out.push(TemplateSummary {
            name,
            has_override: true,
            current_version: Some(version),
            updated_at: Some(updated_at),
            is_modified: false,
            is_default: false,
            is_custom: true,
            selectable: true,
            selectable_series: true,
        });
    }

    // Orden estable global por name ASC (determinista para paginación).
    out.sort_by(|a, b| a.name.cmp(&b.name));
    let total = out.len() as i64;
    let start = (offset as usize).min(out.len());
    let end = start.saturating_add(limit as usize).min(out.len());
    let items = out.drain(start..end).collect();

    Ok((items, total))
}

/// Detalle de una plantilla: source vigente (BD o embebido) y original (read_pool).
pub async fn get_template_detail(pool: &SqlitePool, name: &str) -> AppResult<TemplateDetail> {
    require_known_template(pool, name).await?;
    let original = embedded_source(name).unwrap_or_default();
    let is_default = is_allowlisted(name);
    let selectable = selectable_flag(name, is_default);
    let selectable_series = selectable_series_flag(name, is_default);
    let row = sqlx::query(
        "SELECT t.updated_at AS updated_at, v.version AS version, v.source AS source \
         FROM templates t JOIN template_versions v ON v.id = t.current_version_id \
         WHERE t.name = ?",
    )
    .bind(name)
    .fetch_optional(pool)
    .await?;

    match row {
        Some(r) => {
            let source: String = r.try_get("source").unwrap_or_default();
            Ok(TemplateDetail {
                is_modified: is_default && source != original,
                name: name.to_string(),
                source,
                original_source: original,
                current_version: Some(r.try_get("version").unwrap_or_default()),
                updated_at: Some(r.try_get("updated_at").unwrap_or_default()),
                is_default,
                is_custom: !is_default,
                selectable,
                selectable_series,
            })
        }
        None => {
            // Solo puede ocurrir para embebidas sin override (require_known lo
            // habría rechazado para una ad-hoc inexistente).
            Ok(TemplateDetail {
                name: name.to_string(),
                source: original.clone(),
                original_source: original,
                current_version: None,
                updated_at: None,
                is_modified: false,
                is_default,
                is_custom: !is_default,
                selectable,
                selectable_series,
            })
        }
    }
}

/// Historial de versiones de una plantilla, de más reciente a más antigua.
pub async fn list_versions(pool: &SqlitePool, name: &str) -> AppResult<Vec<TemplateVersion>> {
    require_known_template(pool, name).await?;
    let rows = sqlx::query(&format!(
        "SELECT {VERSION_COLUMNS} FROM template_versions \
         WHERE template_name = ? ORDER BY version DESC"
    ))
    .bind(name)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(row_to_version).collect())
}

/// Publica `source` como nueva versión vigente de `name` (write_pool, 1 tx).
/// Secuencia: `MAX(version)+1` por plantilla dentro de la transacción.
/// La plantilla debe ser embebida o ad-hoc ya existente en BD.
pub async fn publish_version(
    pool: &SqlitePool,
    name: &str,
    source: &str,
    note: Option<&str>,
    created_by: Option<&str>,
) -> AppResult<TemplateVersion> {
    require_known_template(pool, name).await?;
    publish_version_unchecked(pool, name, source, note, created_by).await
}

/// Inserta una nueva versión y la marca vigente SIN comprobar existencia previa.
/// Solo para uso interno (creación ad-hoc dentro de una tx ya validada).
async fn publish_version_unchecked(
    pool: &SqlitePool,
    name: &str,
    source: &str,
    note: Option<&str>,
    created_by: Option<&str>,
) -> AppResult<TemplateVersion> {
    let now = now_utc();
    let mut tx = pool.begin().await?;
    let created = publish_version_in_tx(&mut tx, name, source, note, created_by, &now).await?;
    tx.commit().await?;
    Ok(created)
}

async fn publish_version_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    name: &str,
    source: &str,
    note: Option<&str>,
    created_by: Option<&str>,
    now: &str,
) -> AppResult<TemplateVersion> {
    let next: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(version), 0) + 1 FROM template_versions WHERE template_name = ?",
    )
    .bind(name)
    .fetch_one(&mut **tx)
    .await?;

    let version_id = sqlx::query(
        "INSERT INTO template_versions (template_name, version, source, note, created_by, created_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(name)
    .bind(next)
    .bind(source)
    .bind(note)
    .bind(created_by)
    .bind(now)
    .execute(&mut **tx)
    .await?
    .last_insert_rowid();

    sqlx::query(
        "INSERT INTO templates (name, current_version_id, updated_at) VALUES (?, ?, ?) \
         ON CONFLICT(name) DO UPDATE SET \
             current_version_id = excluded.current_version_id, \
             updated_at = excluded.updated_at",
    )
    .bind(name)
    .bind(version_id)
    .bind(now)
    .execute(&mut **tx)
    .await?;

    let row = sqlx::query(&format!(
        "SELECT {VERSION_COLUMNS} FROM template_versions WHERE id = ?"
    ))
    .bind(version_id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(row_to_version(&row))
}

/// Crea una plantilla ad-hoc nueva (v1). Falla con 409 si el nombre ya
/// existe como embebida o como ad-hoc. NO valida la compilación del
/// source (eso lo hace la API antes de llamar, contra el entorno candidato).
pub async fn create_custom_template(
    pool: &SqlitePool,
    name: &str,
    source: &str,
    note: Option<&str>,
    created_by: Option<&str>,
) -> AppResult<TemplateVersion> {
    validate_custom_name(name)?;
    if is_allowlisted(name) || exists_custom_template(pool, name).await? {
        return Err(AppError::Conflict(format!(
            "la plantilla ya existe: {name}"
        )));
    }
    let now = now_utc();
    let mut tx = pool.begin().await?;
    let dup = sqlx::query("SELECT 1 AS one FROM templates WHERE name = ? LIMIT 1")
        .bind(name)
        .fetch_optional(&mut *tx)
        .await?;
    if dup.is_some() {
        return Err(AppError::Conflict(format!(
            "la plantilla ya existe: {name}"
        )));
    }
    let created = publish_version_in_tx(&mut tx, name, source, note, created_by, &now).await?;
    tx.commit().await?;
    Ok(created)
}

/// Borra una plantilla ad-hoc (fila en `templates` + sus versiones).
/// 403 si es embebida; 404 si no existe como ad-hoc.
pub async fn delete_custom_template(pool: &SqlitePool, name: &str) -> AppResult<()> {
    if is_allowlisted(name) {
        return Err(AppError::Forbidden(format!(
            "no se puede borrar una plantilla por defecto: {name}"
        )));
    }
    let mut tx = pool.begin().await?;
    let res = sqlx::query("DELETE FROM templates WHERE name = ?")
        .bind(name)
        .execute(&mut *tx)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!(
            "plantilla no encontrada: {name}"
        )));
    }
    sqlx::query("DELETE FROM template_versions WHERE template_name = ?")
        .bind(name)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Source histórico de la versión `version` de `name` (404 si no existe).
/// Permite a la API validar el candidato contra el entorno actual ANTES
/// de republicar nada (un source histórico puede no compilar hoy).
pub async fn version_source(pool: &SqlitePool, name: &str, version: i64) -> AppResult<String> {
    require_known_template(pool, name).await?;
    let row =
        sqlx::query("SELECT source FROM template_versions WHERE template_name = ? AND version = ?")
            .bind(name)
            .bind(version)
            .fetch_optional(pool)
            .await?;
    let Some(row) = row else {
        return Err(AppError::NotFound(format!(
            "versión {version} no encontrada para {name}"
        )));
    };
    Ok(row.try_get("source").unwrap_or_default())
}

// Nota: restore/reset NO viven aquí a propósito. Republicar un source
// histórico (o el embebido) exige validarlo contra el entorno candidato
// actual antes de persistir; esa orquestación (lock + validate + publish +
// reload + verificación) está en `crate::api::templates`. Exponer aquí un
// publish directo sin validación reintroduciría la divergencia DB/runtime.

#[cfg(test)]
mod tests {
    /// `is_selectable_template` solo admite plantillas de detalle seleccionables.
    #[test]
    fn is_selectable_template_accepts_detail_templates_only() {
        for name in ["post.html", "podcast.html", "show.html", "detail.html"] {
            assert!(
                crate::public::templates::is_selectable_template(name),
                "{name} debería ser seleccionable"
            );
        }
        for name in ["episode.html", "home.html", "series.html"] {
            assert!(
                !crate::public::templates::is_selectable_template(name),
                "{name} NO debería ser seleccionable"
            );
        }
    }

    /// `is_selectable_series_template` solo admite plantillas de landing de serie.
    #[test]
    fn is_selectable_series_template_accepts_series_templates_only() {
        assert!(crate::public::templates::is_selectable_series_template(
            "series.html"
        ));
        for name in [
            "post.html",
            "podcast.html",
            "show.html",
            "detail.html",
            "episode.html",
            "home.html",
        ] {
            assert!(
                !crate::public::templates::is_selectable_series_template(name),
                "{name} NO debería ser seleccionable como plantilla de serie"
            );
        }
    }
}
