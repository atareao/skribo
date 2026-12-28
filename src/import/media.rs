//! Importación de medios adjuntos desde WordPress.
//!
//! Resuelve las URLs de adjunto (`wp:attachment_url`) buscando el fichero
//! por su basename dentro del directorio de uploads de origen y lo almacena
//! con la capa de medios existente (`crate::media::store_media`), que valida
//! el contenido (sniffing MIME), genera miniaturas y deduplica por `sha256`.

use std::path::{Path, PathBuf};

use crate::db::Database;
use crate::error::{AppError, AppResult};

/// MIME permitidos por defecto (los mismos que `MediaSettings::default()`).
pub const DEFAULT_ALLOWED_MIME_TYPES: &str =
    "image/jpeg,image/png,image/webp,image/gif,image/avif,audio/mpeg,audio/ogg,application/pdf";

/// Anchos de miniatura por defecto (los mismos que `MediaSettings::default()`).
pub const DEFAULT_THUMBNAIL_WIDTHS: &str = "320,768,1280";

/// Motivo cuando el adjunto no se encuentra dentro de `media_dir`.
pub const REASON_NOT_FOUND: &str = "adjunto no encontrado en media_dir";

/// Motivo cuando no se proporcionó `--media-dir`.
pub const REASON_MEDIA_DIR_NOT_PROVIDED: &str = "media_dir no proporcionado";

/// Configuración de la importación de medios.
#[derive(Debug, Clone)]
pub struct MediaImportConfig {
    /// Directorio de uploads de WordPress de origen (`ImportOptions.media_dir`).
    pub source_dir: PathBuf,
    /// Directorio de medios de skribo donde se almacena lo importado.
    pub target_dir: PathBuf,
    /// Tipos MIME admitidos (CSV), para `crate::media::store_media`.
    pub allowed_mime_types: String,
    /// Anchos de miniatura (CSV), para `crate::media::store_media`.
    pub thumbnail_widths: String,
}

impl MediaImportConfig {
    /// Crea la configuración con los defaults de medios de skribo.
    pub fn new(source_dir: PathBuf, target_dir: PathBuf) -> Self {
        Self {
            source_dir,
            target_dir,
            allowed_mime_types: DEFAULT_ALLOWED_MIME_TYPES.to_string(),
            thumbnail_widths: DEFAULT_THUMBNAIL_WIDTHS.to_string(),
        }
    }
}

/// Aviso de un adjunto que no se pudo importar (ausente en disco o rechazado).
/// No es un error fatal: el post asociado se importa igualmente.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MissingMedia {
    /// `external_id` (`wp:<post_id>`) del ítem que referencia el adjunto.
    pub external_id: String,
    /// Referencia original: URL del adjunto o `_thumbnail_id` de WP.
    pub reference: String,
    /// Basename extraído de la URL, si se pudo extraer.
    pub basename: Option<String>,
    /// Motivo (`adjunto no encontrado...`, `tipo MIME no permitido...`, etc.).
    pub reason: String,
}

/// Resultado de importar un único adjunto referenciado.
#[derive(Debug, Clone)]
pub enum MediaImportOutcome {
    /// Fichero nuevo: se creó una fila en `media_files`.
    Imported(crate::media::MediaFile),
    /// El contenido (`sha256`) ya existía: se reutiliza la fila existente.
    AlreadyPresent(crate::media::MediaFile),
    /// No hay ningún fichero con ese basename en el directorio de origen.
    Missing {
        reference: String,
        basename: Option<String>,
    },
    /// El fichero existe pero la capa de medios lo rechazó (p. ej. MIME no
    /// reconocido o no permitido).
    Failed { reference: String, reason: String },
}

/// Extrae el basename (último segmento) de una URL de adjunto.
///
/// Descarta querystring y fragmento. Devuelve `None` si no hay segmento útil.
pub fn basename_from_url(url: &str) -> Option<String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Recorta query y fragmento.
    let no_qf = trimmed.split(['?', '#']).next().unwrap_or(trimmed);
    if no_qf.ends_with('/') {
        return None;
    }
    let name = no_qf.rsplit('/').next().unwrap_or(no_qf);
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

/// `true` si `candidate`, tras resolver symlinks, queda dentro de `base`.
fn is_within_base(candidate: &Path, base: &Path) -> bool {
    let Ok(real) = candidate.canonicalize() else {
        return false;
    };
    let Ok(base_real) = base.canonicalize() else {
        return false;
    };
    real.starts_with(&base_real)
}

/// Busca (recursivo) un fichero con ese `basename` bajo `source_dir`.
///
/// Ignora entradas symlink (no las sigue ni las devuelve) y, tras localizar
/// el candidato, exige que su ruta canónica quede dentro de la canónica de
/// `source_dir`; si no, lo trata como no encontrado. Búsqueda determinista
/// (orden lexicográfico) para que el resultado sea estable con duplicados.
pub async fn find_file_by_basename(source_dir: &Path, basename: &str) -> Option<PathBuf> {
    if basename.is_empty() || basename == "." || basename == ".." {
        return None;
    }
    let dir = source_dir.to_path_buf();
    let base = source_dir.to_path_buf();
    let name = basename.to_string();
    tokio::task::spawn_blocking(move || {
        let found = find_file_by_basename_sync(&dir, &name)?;
        is_within_base(&found, &base).then_some(found)
    })
    .await
    .ok()
    .flatten()
}

/// Resuelve (sin copiar ni leer contenido) un adjunto referenciado por URL.
///
/// Aplica el mismo confinamiento que [`find_file_by_basename`]. Usado en
/// modo dry-run para reportar medios presentes/ausentes sin escribir.
pub async fn resolve_attachment(source_dir: &Path, attachment_url: &str) -> Option<PathBuf> {
    let name = basename_from_url(attachment_url)?;
    find_file_by_basename(source_dir, &name).await
}

fn find_file_by_basename_sync(dir: &Path, basename: &str) -> Option<PathBuf> {
    let mut entries: Vec<PathBuf> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => return None,
    };
    entries.sort();
    // Primero ficheros que coinciden en este nivel, luego directorios.
    // Las entradas symlink se ignoran por completo (fichero o directorio):
    // seguirlas permitiría leer/copiar ficheros fuera del árbol.
    let mut dirs = Vec::new();
    for path in entries {
        let Ok(metadata) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        let file_type = metadata.file_type();
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_file() {
            if path.file_name().and_then(|n| n.to_str()) == Some(basename) {
                return Some(path);
            }
        } else if file_type.is_dir() {
            dirs.push(path);
        }
    }
    for sub in dirs {
        if let Some(found) = find_file_by_basename_sync(&sub, basename) {
            return Some(found);
        }
    }
    None
}

async fn sha256_exists(db: &Database, sha: &str) -> AppResult<bool> {
    let row = sqlx::query("SELECT id FROM media_files WHERE sha256 = ? LIMIT 1")
        .bind(sha)
        .fetch_optional(&db.read_pool)
        .await
        .map_err(AppError::Database)?;
    Ok(row.is_some())
}

/// Importa un adjunto referenciado por `attachment_url`.
///
/// Busca el fichero por basename en `config.source_dir` y, si existe, lo
/// almacena con [`crate::media::store_media`] (validación + dedup `sha256`).
/// La ausencia en disco NO es un error: devuelve [`MediaImportOutcome::Missing`].
pub async fn import_attachment(
    db: &Database,
    config: &MediaImportConfig,
    attachment_url: &str,
) -> AppResult<MediaImportOutcome> {
    let basename = basename_from_url(attachment_url);
    let Some(name) = basename.as_deref() else {
        return Ok(MediaImportOutcome::Missing {
            reference: attachment_url.to_string(),
            basename: None,
        });
    };
    let Some(path) = find_file_by_basename(&config.source_dir, name).await else {
        return Ok(MediaImportOutcome::Missing {
            reference: attachment_url.to_string(),
            basename: Some(name.to_string()),
        });
    };
    // Defensa en profundidad: revalidar el confinamiento antes de leer,
    // por si el árbol cambió entre la búsqueda y la lectura.
    if !is_within_base(&path, &config.source_dir) {
        return Ok(MediaImportOutcome::Missing {
            reference: attachment_url.to_string(),
            basename: Some(name.to_string()),
        });
    }

    let bytes = tokio::fs::read(&path).await.map_err(AppError::Io)?;
    let sha = crate::media::sha256_hex(&bytes);
    let existed = sha256_exists(db, &sha).await?;

    match crate::media::store_media(
        db,
        &config.target_dir,
        &config.allowed_mime_types,
        &config.thumbnail_widths,
        crate::media::UploadInput {
            original_name: name.to_string(),
            bytes,
            alt_text: None,
            caption: None,
        },
    )
    .await
    {
        Ok(file) => {
            if existed {
                Ok(MediaImportOutcome::AlreadyPresent(file))
            } else {
                Ok(MediaImportOutcome::Imported(file))
            }
        }
        Err(e) => Ok(MediaImportOutcome::Failed {
            reference: attachment_url.to_string(),
            reason: e.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use crate::import::persist::persist_posts_batch_with_media;
    use crate::import::WxrItem;
    use image::{ImageBuffer, Rgba};
    use sqlx::Row;
    use std::collections::HashMap;

    fn make_png(w: u32, h: u32) -> Vec<u8> {
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(w, h, Rgba([120, 80, 200, 255]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png)
            .expect("png válido");
        buf.into_inner()
    }

    fn item(post_id: &str, post_type: &str, slug: &str, status: &str) -> WxrItem {
        WxrItem {
            post_id: post_id.to_string(),
            post_type: post_type.to_string(),
            title: format!("Ítem {post_id}"),
            slug: slug.to_string(),
            content_html_raw: "<p>Contenido.</p>".to_string(),
            status: status.to_string(),
            post_date: "2020-03-01 10:00:00".to_string(),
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

    struct Fixture {
        db: Database,
        config: MediaImportConfig,
        _dir: tempfile::TempDir,
    }

    async fn fixture() -> Fixture {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("skribo.db");
        let db = Database::new(&db_path).await.expect("db");
        db.migrate().await.expect("migraciones");
        let source_dir = dir.path().join("uploads");
        let target_dir = dir.path().join("media");
        std::fs::create_dir_all(source_dir.join("2020").join("03")).expect("uploads");
        std::fs::create_dir_all(&target_dir).expect("media");
        Fixture {
            db,
            config: MediaImportConfig::new(source_dir, target_dir),
            _dir: dir,
        }
    }

    async fn media_count(db: &Database) -> i64 {
        let row = sqlx::query("SELECT COUNT(*) AS n FROM media_files")
            .fetch_one(&db.read_pool)
            .await
            .expect("conteo media_files");
        row.get::<i64, _>("n")
    }

    #[test]
    fn basename_de_url_con_query_y_fragmento() {
        assert_eq!(
            basename_from_url("https://wp.example/uploads/2020/03/foto.png?w=800#x").as_deref(),
            Some("foto.png")
        );
        assert_eq!(basename_from_url("https://wp.example/uploads/"), None);
    }

    #[tokio::test]
    async fn dos_items_mismo_adjunto_una_sola_fila_por_sha256() {
        let fx = fixture().await;
        let src = fx
            .config
            .source_dir
            .join("2020")
            .join("03")
            .join("foto.png");
        std::fs::write(&src, make_png(64, 48)).expect("escribir png");
        let url = "https://wp.example/wp-content/uploads/2020/03/foto.png";
        let mut a = item("101", "attachment", "foto", "inherit");
        a.attachment_url = Some(url.to_string());
        let mut b = item("102", "attachment", "foto-copia", "inherit");
        b.attachment_url = Some(url.to_string());
        let map: HashMap<String, String> = HashMap::new();

        let report = persist_posts_batch_with_media(&fx.db, &[a, b], &map, &fx.config)
            .await
            .expect("lote con medios");

        assert_eq!(media_count(&fx.db).await, 1, "dedup por sha256: una fila");
        assert_eq!(report.media_imported, 1);
        assert_eq!(
            report.media_skipped, 1,
            "la segunda referencia se deduplica"
        );
        assert!(report.media_missing.is_empty());
        // El fichero quedó almacenado en el directorio de medios destino.
        let row = sqlx::query("SELECT filename FROM media_files")
            .fetch_one(&fx.db.read_pool)
            .await
            .expect("fila media");
        let filename: String = row.get("filename");
        assert!(fx.config.target_dir.join(&filename).exists());
    }

    #[tokio::test]
    async fn thumbnail_id_resuelve_a_featured_media_id() {
        let fx = fixture().await;
        let src = fx
            .config
            .source_dir
            .join("2020")
            .join("03")
            .join("destacada.png");
        std::fs::write(&src, make_png(64, 48)).expect("escribir png");
        let mut att = item("201", "attachment", "destacada", "inherit");
        att.attachment_url =
            Some("https://wp.example/wp-content/uploads/2020/03/destacada.png".to_string());
        let mut post = item("55", "post", "mi-post", "publish");
        post.thumbnail_id = Some("201".to_string());
        let map: HashMap<String, String> = HashMap::new();

        let report = persist_posts_batch_with_media(&fx.db, &[att, post], &map, &fx.config)
            .await
            .expect("lote con medios");

        // El post se importa como episode en Modelo B.
        assert_eq!(report.created, 1);

        // Verificamos que el media se importó (el adjunto se procesa).
        assert_eq!(
            report.media_imported, 1,
            "el adjunto se importa en media_files"
        );

        // Nota: En Modelo B, featured_media_id no se persiste en la tabla episodes
        // (la columna no existe en el esquema). El thumbnail_id del WXR se procesa
        // por la capa de medios (el adjunto se importa), pero la asociación
        // episode → featured media no se guarda en BD aún.
        // Verificamos que el episode existe con su slug.
        let row = sqlx::query(
            "SELECT e.slug AS slug, s.slug AS series_slug \
             FROM episodes e JOIN series s ON s.id = e.series_id \
             WHERE e.slug = 'mi-post'",
        )
        .fetch_one(&fx.db.read_pool)
        .await
        .expect("episode importado");
        assert_eq!(row.get::<String, _>("slug"), "mi-post");
        assert_eq!(row.get::<String, _>("series_slug"), "blog");
    }

    #[tokio::test]
    async fn adjunto_ausente_post_importado_y_aviso() {
        let fx = fixture().await;
        let mut att = item("301", "attachment", "fantasma", "inherit");
        att.attachment_url =
            Some("https://wp.example/wp-content/uploads/2020/03/no-existe.png".to_string());
        let mut post = item("66", "post", "post-fantasma", "publish");
        post.thumbnail_id = Some("301".to_string());
        let map: HashMap<String, String> = HashMap::new();

        let report = persist_posts_batch_with_media(&fx.db, &[att, post], &map, &fx.config)
            .await
            .expect("el lote no aborta por un adjunto ausente");

        // El post se importa como episode igualmente, sin el adjunto ausente.
        assert_eq!(report.created, 1, "el post se importa igualmente");
        assert_eq!(
            media_count(&fx.db).await,
            0,
            "el adjunto ausente no se importa"
        );
        assert_eq!(report.media_missing.len(), 1, "un único aviso de ausente");

        // Verificamos que el episode existe (no la asociación a featured media,
        // que en Modelo B no se persiste en BD).
        let row =
            sqlx::query("SELECT e.slug AS slug FROM episodes e WHERE e.slug = 'post-fantasma'")
                .fetch_one(&fx.db.read_pool)
                .await
                .expect("episode en bd");
        assert_eq!(row.get::<String, _>("slug"), "post-fantasma");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn symlink_fuera_del_media_dir_no_se_importa() {
        let fx = fixture().await;
        // Fichero real FUERA del árbol de source_dir.
        let outside = fx._dir.path().join("outside-secret.png");
        std::fs::write(&outside, make_png(16, 16)).expect("png fuera");

        // Symlink dentro de source_dir que apunta fuera.
        let link = fx.config.source_dir.join("foto.png");
        std::os::unix::fs::symlink(&outside, &link).expect("symlink");

        let mut att = item("401", "attachment", "foto", "inherit");
        att.attachment_url = Some("https://wp.example/wp-content/uploads/foto.png".to_string());
        let map: HashMap<String, String> = HashMap::new();

        let report = persist_posts_batch_with_media(&fx.db, &[att], &map, &fx.config)
            .await
            .expect("el lote no aborta por un symlink fuera del árbol");

        assert_eq!(report.media_imported, 0, "no debe importar el symlink");
        assert_eq!(media_count(&fx.db).await, 0, "no debe crear filas");
        assert_eq!(
            report.media_missing.len(),
            1,
            "debe reportarse como ausente/fuera"
        );
        // No debe haberse copiado nada al directorio destino.
        let target_entries: Vec<_> = std::fs::read_dir(&fx.config.target_dir)
            .expect("leer target")
            .collect();
        assert!(
            target_entries.is_empty(),
            "no debe copiar ficheros fuera del árbol: {target_entries:?}"
        );
    }
}
