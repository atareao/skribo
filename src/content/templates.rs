//! Persistencia de plantillas públicas editables (versiones en BD).
//!
//! Modelo: sin fila en `templates` la plantilla vigente es la embebida
//! (`rust-embed`). Cada publicación inserta una fila en `template_versions`
//! con secuencia `version` por plantilla y actualiza
//! `templates.current_version_id`. Allowlist cerrada: solo los nombres
//! embebidos son operables; cualquier otro nombre → 404.

use serde::Serialize;
use sqlx::{Row, SqlitePool};

use crate::error::{AppError, AppResult};
use crate::public::templates::{embedded_source, is_allowlisted};

fn now_utc() -> String {
    chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn require_allowlisted(name: &str) -> AppResult<()> {
    if is_allowlisted(name) {
        Ok(())
    } else {
        Err(AppError::NotFound(format!(
            "plantilla no encontrada: {name}"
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

/// Lista las 10 plantillas de la allowlist con su estado (read_pool).
pub async fn list_templates(pool: &SqlitePool) -> AppResult<Vec<TemplateSummary>> {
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
        match by_name.get(&name) {
            Some((version, source, updated_at)) => out.push(TemplateSummary {
                is_modified: embedded_source(&name).as_deref() != Some(source.as_str()),
                name,
                has_override: true,
                current_version: Some(*version),
                updated_at: Some(updated_at.clone()),
            }),
            None => out.push(TemplateSummary {
                name,
                has_override: false,
                current_version: None,
                updated_at: None,
                is_modified: false,
            }),
        }
    }
    Ok(out)
}

/// Detalle de una plantilla: source vigente (BD o embebido) y original (read_pool).
pub async fn get_template_detail(pool: &SqlitePool, name: &str) -> AppResult<TemplateDetail> {
    require_allowlisted(name)?;
    let original = embedded_source(name).unwrap_or_default();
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
                is_modified: source != original,
                name: name.to_string(),
                source,
                original_source: original,
                current_version: Some(r.try_get("version").unwrap_or_default()),
                updated_at: Some(r.try_get("updated_at").unwrap_or_default()),
            })
        }
        None => Ok(TemplateDetail {
            name: name.to_string(),
            source: original.clone(),
            original_source: original,
            current_version: None,
            updated_at: None,
            is_modified: false,
        }),
    }
}

/// Historial de versiones de una plantilla, de más reciente a más antigua.
pub async fn list_versions(pool: &SqlitePool, name: &str) -> AppResult<Vec<TemplateVersion>> {
    require_allowlisted(name)?;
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
pub async fn publish_version(
    pool: &SqlitePool,
    name: &str,
    source: &str,
    note: Option<&str>,
    created_by: Option<&str>,
) -> AppResult<TemplateVersion> {
    require_allowlisted(name)?;
    let now = now_utc();
    let mut tx = pool.begin().await?;

    let next: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(version), 0) + 1 FROM template_versions WHERE template_name = ?",
    )
    .bind(name)
    .fetch_one(&mut *tx)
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
    .bind(&now)
    .execute(&mut *tx)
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
    .bind(&now)
    .execute(&mut *tx)
    .await?;

    let row = sqlx::query(&format!(
        "SELECT {VERSION_COLUMNS} FROM template_versions WHERE id = ?"
    ))
    .bind(version_id)
    .fetch_one(&mut *tx)
    .await?;
    let created = row_to_version(&row);

    tx.commit().await?;
    Ok(created)
}

/// Source histórico de la versión `version` de `name` (404 si no existe).
/// Permite a la API validar el candidato contra el entorno actual ANTES
/// de republicar nada (un source histórico puede no compilar hoy).
pub async fn version_source(pool: &SqlitePool, name: &str, version: i64) -> AppResult<String> {
    require_allowlisted(name)?;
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
