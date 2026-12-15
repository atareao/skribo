//! Persistencia de temas CSS versionados (espejo de `content::templates`).
//!
//! Modelo: css_themes (tema vigente) + css_theme_versions (historial).
//! - css_themes: name PK, current_version_id FK a css_theme_versions.id,
//!   is_active (único parcial), is_embedded (solo 'global'), description.
//! - css_theme_versions: id PK, theme_name, version (secuencia por tema),
//!   css_content, note, created_by, created_at.

use serde::Serialize;
use sqlx::{Row, SqlitePool};

use crate::error::{AppError, AppResult};

/// CSS de fallback embebido (mismo contenido que seed v1 de 'global').
pub const FALLBACK_CSS: &str = include_str!("../static/css/main.css");

/// Valida CSS: no vacío, <= 1 MiB, llaves balanceadas ({ == }).
pub fn validate_css(source: &str) -> Result<(), String> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err("CSS vacío".to_string());
    }
    if source.len() > 1_048_576 {
        return Err("CSS supera 1 MiB".to_string());
    }
    let mut balance = 0i64;
    for ch in source.chars() {
        if ch == '{' {
            balance += 1;
        } else if ch == '}' {
            balance -= 1;
            if balance < 0 {
                return Err("Llaves no balanceadas: '}' antes de '{'".to_string());
            }
        }
    }
    if balance != 0 {
        return Err("Llaves no balanceadas: '{' sin cerrar".to_string());
    }
    Ok(())
}

/// Resumen de un tema para el listado admin.
#[derive(Debug, Clone, Serialize)]
pub struct CssThemeSummary {
    pub name: String,
    pub version: Option<i64>,
    pub is_active: bool,
    pub is_embedded: bool,
    pub description: Option<String>,
    pub updated_at: Option<String>,
}

/// Detalle de un tema: CSS vigente + metadatos.
#[derive(Debug, Clone, Serialize)]
pub struct CssThemeDetail {
    pub name: String,
    pub version: Option<i64>,
    pub css_content: String,
    pub is_active: bool,
    pub is_embedded: bool,
    pub description: Option<String>,
    pub updated_at: Option<String>,
    /// Original embebido (solo para temas embebidos como `global`); `None` en ad-hoc.
    pub embedded_source: Option<String>,
}

/// Una versión histórica de un tema CSS.
#[derive(Debug, Clone, Serialize)]
pub struct CssThemeVersion {
    pub id: i64,
    pub theme_name: String,
    pub version: i64,
    pub css_content: String,
    pub note: Option<String>,
    pub created_by: Option<String>,
    pub created_at: String,
}

fn row_to_version(row: &sqlx::sqlite::SqliteRow) -> CssThemeVersion {
    CssThemeVersion {
        id: row.try_get("id").unwrap_or_default(),
        theme_name: row.try_get("theme_name").unwrap_or_default(),
        version: row.try_get("version").unwrap_or_default(),
        css_content: row.try_get("css_content").unwrap_or_default(),
        note: row.try_get("note").ok().flatten(),
        created_by: row.try_get("created_by").ok().flatten(),
        created_at: row.try_get("created_at").unwrap_or_default(),
    }
}

const VERSION_COLUMNS: &str = "id, theme_name, version, css_content, note, created_by, created_at";

/// Límite máximo de items por página en listados admin (cota de seguridad).
pub const MAX_LIST_LIMIT: i64 = 100;

/// Paginación efectiva de listados: `limit <= 0` → 20 (default); en caso
/// contrario acotado a [`MAX_LIST_LIMIT`]. Única fuente de verdad para que lo
/// servido y lo ecoado en la respuesta admin coincidan.
pub fn clamp_list_limit(limit: i64) -> i64 {
    if limit <= 0 {
        20
    } else {
        limit.clamp(1, MAX_LIST_LIMIT)
    }
}

/// Valida nombre de tema ad-hoc: slug ^[a-z0-9]+(?:-[a-z0-9]+)*$, máx 64, no 'active'.
pub fn is_valid_css_theme_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 64 {
        return false;
    }
    if name == "active" {
        return false; // reservado por ruta estática /api/css/active
    }
    let mut segment_len = 0usize;
    for ch in name.chars() {
        if ch == '-' {
            if segment_len == 0 {
                return false;
            }
            segment_len = 0;
        } else if ch.is_ascii_lowercase() || ch.is_ascii_digit() {
            segment_len += 1;
        } else {
            return false;
        }
    }
    segment_len > 0
}

/// ¿Existe en BD un tema ad-hoc (no embebido) con este nombre?
pub async fn exists_custom_theme(pool: &SqlitePool, name: &str) -> AppResult<bool> {
    if is_embedded_theme_name(name) {
        return Ok(false);
    }
    let row = sqlx::query("SELECT 1 AS one FROM css_themes WHERE name = ? LIMIT 1")
        .bind(name)
        .fetch_optional(pool)
        .await?;
    Ok(row.is_some())
}

/// Nombres de temas embebidos (allowlist cerrada): solo 'global'.
pub fn is_embedded_theme_name(name: &str) -> bool {
    name == "global"
}

/// Source embebido original de un tema (solo 'global').
pub fn embedded_theme_source(name: &str) -> Option<String> {
    if name == "global" {
        Some(FALLBACK_CSS.to_string())
    } else {
        None
    }
}

/// Lista temas (embebidos + ad-hoc) paginada: (items, total).
/// Orden estable global por name ASC para paginación determinista.
pub async fn list_themes(
    pool: &SqlitePool,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<CssThemeSummary>, i64)> {
    let limit = clamp_list_limit(limit);
    let offset = offset.max(0);

    let rows = sqlx::query(
        "SELECT t.name, t.current_version_id, t.is_active, t.is_embedded, \
                t.description, t.updated_at, v.version, v.css_content \
         FROM css_themes t JOIN css_theme_versions v ON v.id = t.current_version_id",
    )
    .fetch_all(pool)
    .await?;

    let mut by_name = std::collections::HashMap::new();
    for row in rows {
        let name: String = row.try_get("name").unwrap_or_default();
        by_name.insert(
            name,
            (
                row.try_get::<i64, _>("version").unwrap_or_default(),
                row.try_get::<i64, _>("current_version_id")
                    .unwrap_or_default(),
                row.try_get::<i64, _>("is_active").unwrap_or_default() != 0,
                row.try_get::<i64, _>("is_embedded").unwrap_or_default() != 0,
                row.try_get("description").ok().flatten(),
                row.try_get("updated_at").ok().flatten(),
                row.try_get::<String, _>("css_content").unwrap_or_default(),
            ),
        );
    }

    let mut out = Vec::new();

    // Embebidos: solo 'global'.
    {
        let name = "global";
        let is_embedded = true;
        match by_name.get(name) {
            Some((version, _cv_id, is_active, _is_emb, description, updated_at, _source)) => {
                out.push(CssThemeSummary {
                    name: name.to_string(),
                    version: Some(*version),
                    is_active: *is_active,
                    is_embedded,
                    description: description.clone(),
                    updated_at: updated_at.clone(),
                });
            }
            None => out.push(CssThemeSummary {
                name: name.to_string(),
                version: None,
                is_active: false,
                is_embedded,
                description: Some(
                    "Global base style - default minimal styles for readability".to_string(),
                ),
                updated_at: None,
            }),
        }
    }

    // Ad-hoc: filas en BD cuyo nombre no es embebido.
    type AdhocEntry = (
        String,
        (i64, i64, bool, bool, Option<String>, Option<String>, String),
    );
    let mut customs: Vec<AdhocEntry> = by_name
        .into_iter()
        .filter(|(name, _)| !is_embedded_theme_name(name))
        .collect();
    customs.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, (version, _cv_id, is_active, _is_emb, description, updated_at, _source)) in customs {
        out.push(CssThemeSummary {
            name,
            version: Some(version),
            is_active,
            is_embedded: false,
            description,
            updated_at,
        });
    }

    out.sort_by(|a, b| a.name.cmp(&b.name));
    let total = out.len() as i64;
    let start = (offset as usize).min(out.len());
    let end = start.saturating_add(limit as usize).min(out.len());
    let items = out.drain(start..end).collect();

    Ok((items, total))
}

/// Detalle de un tema: CSS vigente (BD o embebido) + metadatos.
pub async fn get_theme_detail(pool: &SqlitePool, name: &str) -> AppResult<CssThemeDetail> {
    if !is_embedded_theme_name(name) && !exists_custom_theme(pool, name).await? {
        return Err(AppError::NotFound(format!(
            "tema CSS no encontrado: {name}"
        )));
    }
    let original = embedded_theme_source(name).unwrap_or_default();
    let is_embedded = is_embedded_theme_name(name);
    let embedded_source = if is_embedded {
        Some(original.clone())
    } else {
        None
    };

    let row = sqlx::query(
        "SELECT t.current_version_id, t.is_active, t.is_embedded, t.description, \
                t.updated_at, v.version, v.css_content \
         FROM css_themes t JOIN css_theme_versions v ON v.id = t.current_version_id \
         WHERE t.name = ?",
    )
    .bind(name)
    .fetch_optional(pool)
    .await?;

    match row {
        Some(r) => {
            let version: i64 = r.try_get("version").unwrap_or_default();
            let css_content: String = r.try_get("css_content").unwrap_or_default();
            Ok(CssThemeDetail {
                name: name.to_string(),
                version: Some(version),
                css_content,
                is_active: r.try_get::<i64, _>("is_active").unwrap_or_default() != 0,
                is_embedded,
                description: r.try_get("description").ok().flatten(),
                updated_at: r.try_get("updated_at").ok().flatten(),
                embedded_source,
            })
        }
        None => {
            // Solo embebido sin override.
            Ok(CssThemeDetail {
                name: name.to_string(),
                version: None,
                css_content: original,
                is_active: false,
                is_embedded,
                description: Some(
                    "Global base style - default minimal styles for readability".to_string(),
                ),
                updated_at: None,
                embedded_source,
            })
        }
    }
}

/// Historial de versiones de un tema, de más reciente a más antigua.
pub async fn list_versions(pool: &SqlitePool, name: &str) -> AppResult<Vec<CssThemeVersion>> {
    if !is_embedded_theme_name(name) && !exists_custom_theme(pool, name).await? {
        return Err(AppError::NotFound(format!(
            "tema CSS no encontrado: {name}"
        )));
    }
    let rows = sqlx::query(&format!(
        "SELECT {VERSION_COLUMNS} FROM css_theme_versions \
         WHERE theme_name = ? ORDER BY version DESC"
    ))
    .bind(name)
    .fetch_all(pool)
    .await?;
    Ok(rows.iter().map(row_to_version).collect())
}

/// Source histórico de la versión `version` de `name` (404 si no existe).
pub async fn version_source(pool: &SqlitePool, name: &str, version: i64) -> AppResult<String> {
    if !is_embedded_theme_name(name) && !exists_custom_theme(pool, name).await? {
        return Err(AppError::NotFound(format!(
            "tema CSS no encontrado: {name}"
        )));
    }
    let row = sqlx::query(
        "SELECT css_content FROM css_theme_versions WHERE theme_name = ? AND version = ?",
    )
    .bind(name)
    .bind(version)
    .fetch_optional(pool)
    .await?;
    let Some(row) = row else {
        return Err(AppError::NotFound(format!(
            "versión {version} no encontrada para {name}"
        )));
    };
    Ok(row.try_get("css_content").unwrap_or_default())
}

/// Publica `css_content` como nueva versión vigente de `name` (write_pool, 1 tx).
/// Secuencia: MAX(version)+1 por tema dentro de la transacción.
/// El tema debe ser embebido o ad-hoc ya existente en BD.
///
/// La existencia se revalida DENTRO de la tx de escritura (re-check atómico) para
/// evitar la carrera read_pool→write_pool que podría resucitar un tema ad-hoc
/// borrado entre el check y el UPSERT.
pub async fn publish_version(
    pool: &SqlitePool,
    name: &str,
    css_content: &str,
    note: Option<&str>,
    created_by: Option<&str>,
) -> AppResult<CssThemeVersion> {
    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let mut tx = pool.begin().await?;

    if !is_embedded_theme_name(name) {
        let exists = sqlx::query("SELECT 1 AS one FROM css_themes WHERE name = ? LIMIT 1")
            .bind(name)
            .fetch_optional(&mut *tx)
            .await?;
        if exists.is_none() {
            return Err(AppError::NotFound(format!(
                "tema CSS no encontrado: {name}"
            )));
        }
    }

    let created = publish_version_in_tx(&mut tx, name, css_content, note, created_by, &now).await?;
    tx.commit().await?;
    Ok(created)
}

async fn publish_version_in_tx(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    name: &str,
    css_content: &str,
    note: Option<&str>,
    created_by: Option<&str>,
    now: &str,
) -> AppResult<CssThemeVersion> {
    let next: i64 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(version), 0) + 1 FROM css_theme_versions WHERE theme_name = ?",
    )
    .bind(name)
    .fetch_one(&mut **tx)
    .await?;

    let version_id = sqlx::query(
        "INSERT INTO css_theme_versions (theme_name, version, css_content, note, created_by, created_at) \
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(name)
    .bind(next)
    .bind(css_content)
    .bind(note)
    .bind(created_by)
    .bind(now)
    .execute(&mut **tx)
    .await?
    .last_insert_rowid();

    let is_embedded = if is_embedded_theme_name(name) {
        1i64
    } else {
        0i64
    };
    sqlx::query(
        "INSERT INTO css_themes (name, current_version_id, is_active, is_embedded, updated_at) VALUES (?, ?, 0, ?, ?) \
         ON CONFLICT(name) DO UPDATE SET \
              current_version_id = excluded.current_version_id, \
              is_embedded = CASE WHEN css_themes.is_embedded = 1 THEN 1 ELSE excluded.is_embedded END, \
              updated_at = excluded.updated_at",
    )
    .bind(name)
    .bind(version_id)
    .bind(is_embedded)
    .bind(now)
    .execute(&mut **tx)
    .await?;

    let row = sqlx::query(&format!(
        "SELECT {VERSION_COLUMNS} FROM css_theme_versions WHERE id = ?"
    ))
    .bind(version_id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(row_to_version(&row))
}

/// Crea un tema ad-hoc nuevo (v1). Falla con 409 si el nombre ya existe.
/// NO valida el CSS (la API lo hace antes contra validate_css).
pub async fn create_custom_theme(
    pool: &SqlitePool,
    name: &str,
    css_content: &str,
    note: Option<&str>,
    created_by: Option<&str>,
) -> AppResult<CssThemeVersion> {
    if !is_valid_css_theme_name(name) {
        return Err(AppError::Validation(format!(
            "nombre de tema CSS inválido: {name} (usa ^[a-z0-9]+(?:-[a-z0-9]+)*$, máx 64 chars, no 'active')"
        )));
    }
    if is_embedded_theme_name(name) || exists_custom_theme(pool, name).await? {
        return Err(AppError::Conflict(format!("el tema ya existe: {name}")));
    }

    let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
    let mut tx = pool.begin().await?;

    // Re-check dentro de la tx.
    let dup = sqlx::query("SELECT 1 AS one FROM css_themes WHERE name = ? LIMIT 1")
        .bind(name)
        .fetch_optional(&mut *tx)
        .await?;
    if dup.is_some() {
        return Err(AppError::Conflict(format!("el tema ya existe: {name}")));
    }

    let created = publish_version_in_tx(&mut tx, name, css_content, note, created_by, &now).await?;
    tx.commit().await?;
    Ok(created)
}

/// Borra un tema ad-hoc (fila en css_themes + sus versiones).
/// 400 si es embebido; 404 si no existe como ad-hoc; 409 si es el tema activo
/// (borrarlo dejaría 0 temas activos: hay que activar otro antes).
pub async fn delete_custom_theme(pool: &SqlitePool, name: &str) -> AppResult<()> {
    if is_embedded_theme_name(name) {
        return Err(AppError::Validation(format!(
            "no se puede borrar un tema embebido: {name}"
        )));
    }
    let mut tx = pool.begin().await?;
    let is_active: Option<i64> =
        sqlx::query_scalar("SELECT is_active FROM css_themes WHERE name = ?")
            .bind(name)
            .fetch_optional(&mut *tx)
            .await?;
    match is_active {
        None => {
            return Err(AppError::NotFound(format!(
                "tema CSS no encontrado: {name}"
            )));
        }
        Some(1) => {
            return Err(AppError::Conflict(format!(
                "no se puede borrar el tema CSS activo: {name} (activa otro tema antes de borrar)"
            )));
        }
        Some(_) => {}
    }
    let res = sqlx::query("DELETE FROM css_themes WHERE name = ?")
        .bind(name)
        .execute(&mut *tx)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound(format!(
            "tema CSS no encontrado: {name}"
        )));
    }
    sqlx::query("DELETE FROM css_theme_versions WHERE theme_name = ?")
        .bind(name)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}

/// Activa un tema (is_active=1 para esa fila, 0 para el resto). Transaccional.
///
/// Existencia y mutación ocurren en la MISMA tx de escritura: si el UPDATE del
/// objetivo no afecta exactamente 1 fila (target borrado entre check y UPDATE),
/// se devuelve 404 SIN commitear (rollback deja la BD intacta, nunca 0 activos).
pub async fn activate_theme(pool: &SqlitePool, name: &str) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "UPDATE css_themes SET is_active = 0, updated_at = datetime('now') WHERE is_active = 1",
    )
    .execute(&mut *tx)
    .await?;
    let res = sqlx::query(
        "UPDATE css_themes SET is_active = 1, updated_at = datetime('now') WHERE name = ?",
    )
    .bind(name)
    .execute(&mut *tx)
    .await?;
    if res.rows_affected() != 1 {
        return Err(AppError::NotFound(format!(
            "tema CSS no encontrado: {name}"
        )));
    }
    tx.commit().await?;
    Ok(())
}

/// Obtiene el tema activo (para endpoint público).
pub async fn get_active_theme(pool: &SqlitePool) -> AppResult<Option<CssThemeDetail>> {
    let row = sqlx::query(
        "SELECT t.name, t.current_version_id, t.is_active, t.is_embedded, t.description, \
                t.updated_at, v.version, v.css_content \
         FROM css_themes t JOIN css_theme_versions v ON v.id = t.current_version_id \
         WHERE t.is_active = 1 LIMIT 1",
    )
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| {
        let name: String = r.try_get("name").unwrap_or_default();
        let is_embedded: bool = r.try_get::<i64, _>("is_embedded").unwrap_or_default() != 0;
        CssThemeDetail {
            name: name.clone(),
            version: Some(r.try_get("version").unwrap_or_default()),
            css_content: r.try_get("css_content").unwrap_or_default(),
            is_active: true,
            is_embedded,
            description: r.try_get("description").ok().flatten(),
            updated_at: r.try_get("updated_at").ok().flatten(),
            embedded_source: if is_embedded {
                embedded_theme_source(&name)
            } else {
                None
            },
        }
    }))
}

/// Obtiene un tema por nombre (para endpoint público /api/css/{name}).
pub async fn get_theme_by_name(pool: &SqlitePool, name: &str) -> AppResult<Option<CssThemeDetail>> {
    if name == "active" {
        return get_active_theme(pool).await;
    }
    if !is_embedded_theme_name(name) && !exists_custom_theme(pool, name).await? {
        return Ok(None);
    }
    let detail = get_theme_detail(pool, name).await?;
    Ok(Some(detail))
}

/// Obtiene el href del CSS activo para plantillas públicas.
/// Formato: `/api/css/active?v={version}&n={name}`.
/// Si no hay tema activo (o BD falla), devuelve `/api/css/active?v=0`; fallo → `warn!`.
pub async fn active_href(pool: &SqlitePool) -> String {
    match get_active_theme(pool).await {
        Ok(Some(t)) => format!("/api/css/active?v={}&n={}", t.version.unwrap_or(0), t.name),
        Ok(None) => "/api/css/active?v=0".to_string(),
        Err(e) => {
            tracing::warn!(
                error = %e,
                "css::active_href: no se pudo leer el tema CSS activo; se sirve el fallback (?v=0)"
            );
            "/api/css/active?v=0".to_string()
        }
    }
}

/// Formatea `updated_at` de SQLite (`YYYY-MM-DD HH:MM:SS`, UTC) como IMF-fixdate.
/// Devuelve `None` si no parsea (el llamador omite la cabecera).
pub fn http_date_from_sqlite(updated_at: &str) -> Option<String> {
    let naive = chrono::NaiveDateTime::parse_from_str(updated_at, "%Y-%m-%d %H:%M:%S").ok()?;
    let secs = naive.and_utc().timestamp();
    if secs < 0 {
        return None;
    }
    let when = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(secs as u64);
    Some(httpdate::fmt_http_date(when))
}
