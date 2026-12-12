//! Almacenamiento de medios: subida, validación (sniffing MIME), dedup SHA-256,
//! miniaturas para imágenes y resolución segura de rutas de servido.
//!
//! Decisiones:
//! - Sniffing MIME por magic bytes propio (sin crate `infer`) + decodificación real
//!   con `image` para imágenes: no se confía en el Content-Type del cliente.
//! - Miniaturas recodificadas a WebP (menor tamaño; encoder soportado por `image`).
//!   No se agrandan y se conserva aspect ratio. La feature `avif` de `image` se
//!   habilita para DECODIFICAR avif subidos (añade coste de build por el codec).
//! - Dedup por SHA-256: si el contenido ya existe, se devuelve la fila existente
//!   sin reescribir ficheros.
//! - Traversal: se rechaza `..`, rutas absolutas, separadores invertidos, NUL y
//!   cualquier ruta que, normalizada, no quede bajo `media_dir`.

use std::path::{Component, Path, PathBuf};

use image::GenericImageView;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;

use crate::db::Database;
use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct MediaFile {
    pub id: String,
    pub filename: String,
    pub original_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub alt_text: Option<String>,
    pub caption: Option<String>,
    pub post_id: Option<String>,
    pub sha256: Option<String>,
    pub variants: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaVariant {
    pub width: u32,
    pub height: u32,
    pub path: String,
    #[serde(default)]
    pub url: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaFileResponse {
    pub id: String,
    pub filename: String,
    pub original_name: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub alt_text: Option<String>,
    pub caption: Option<String>,
    pub post_id: Option<String>,
    pub sha256: Option<String>,
    pub variants: Vec<MediaVariant>,
    pub url: String,
    pub created_at: String,
    pub updated_at: String,
}

impl MediaFileResponse {
    pub fn from_file(f: MediaFile) -> Self {
        f.into_response()
    }
}

impl MediaFile {
    pub fn into_response(self) -> MediaFileResponse {
        let mut variants: Vec<MediaVariant> =
            serde_json::from_str(&self.variants).unwrap_or_default();
        for v in &mut variants {
            if v.url.is_empty() {
                v.url = format!("/media/{}", v.path);
            }
        }
        let url = format!("/media/{}", self.filename);
        MediaFileResponse {
            id: self.id,
            filename: self.filename,
            original_name: self.original_name,
            mime_type: self.mime_type,
            size_bytes: self.size_bytes,
            width: self.width,
            height: self.height,
            alt_text: self.alt_text,
            caption: self.caption,
            post_id: self.post_id,
            sha256: self.sha256,
            variants,
            url,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

/// Sniffing de MIME por magic bytes (no confiar en el cliente).
pub fn sniff_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("image/png");
    }
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some("image/jpeg");
    }
    if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    // AVIF: ....ftypavif / ....ftypavis (ISO BMFF)
    if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
        let brand = &bytes[8..12];
        if brand == b"avif" || brand == b"avis" || brand == b"mif1" {
            return Some("image/avif");
        }
    }
    if bytes.starts_with(b"%PDF-") {
        return Some("application/pdf");
    }
    // MP3: ID3 o frame sync 11 bits
    if bytes.starts_with(b"ID3") {
        return Some("audio/mpeg");
    }
    if bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0 {
        return Some("audio/mpeg");
    }
    // OGG
    if bytes.starts_with(b"OggS") {
        return Some("audio/ogg");
    }
    None
}

pub fn is_image_mime(mime: &str) -> bool {
    matches!(
        mime,
        "image/jpeg" | "image/png" | "image/webp" | "image/gif" | "image/avif"
    )
}

pub fn ext_for_mime(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/avif" => "avif",
        "application/pdf" => "pdf",
        "audio/mpeg" => "mp3",
        "audio/ogg" => "ogg",
        _ => "bin",
    }
}

fn allowed_mime_set(csv: &str) -> std::collections::HashSet<String> {
    csv.split(',')
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// Parsea ESTRICTAMENTE un CSV de anchos de miniatura: no vacío, cada
/// segmento (tras trim) debe ser un entero > 0. Nunca degrada en silencio:
/// cualquier segmento vacío, no numérico o <= 0 es error.
pub fn parse_thumbnail_widths(csv: &str) -> Result<Vec<u32>, String> {
    if csv.trim().is_empty() {
        return Err("lista de anchos vacía".to_string());
    }
    let mut widths: Vec<u32> = Vec::new();
    for seg in csv.split(',') {
        let seg = seg.trim();
        if seg.is_empty() {
            return Err(format!("segmento vacío en '{}'", csv));
        }
        match seg.parse::<u32>() {
            Ok(0) => return Err(format!("ancho inválido '{}': debe ser > 0", seg)),
            Ok(w) => widths.push(w),
            Err(_) => {
                return Err(format!(
                    "ancho inválido '{}': no es un entero positivo",
                    seg
                ))
            }
        }
    }
    widths.sort_unstable();
    widths.dedup();
    Ok(widths)
}

/// Longitudes máximas (en caracteres) de metadatos de media.
pub const MAX_ORIGINAL_NAME_CHARS: usize = 255;
pub const MAX_ALT_TEXT_CHARS: usize = 1024;
pub const MAX_CAPTION_CHARS: usize = 1024;

fn check_len(field: &str, value: &str, max: usize) -> AppResult<()> {
    if value.chars().count() > max {
        return Err(AppError::Validation(format!(
            "{} supera el máximo de {} caracteres",
            field, max
        )));
    }
    Ok(())
}

fn validate_media_lengths(
    original_name: &str,
    alt_text: &Option<String>,
    caption: &Option<String>,
) -> AppResult<()> {
    check_len("original_name", original_name, MAX_ORIGINAL_NAME_CHARS)?;
    if let Some(v) = alt_text {
        check_len("alt_text", v, MAX_ALT_TEXT_CHARS)?;
    }
    if let Some(v) = caption {
        check_len("caption", v, MAX_CAPTION_CHARS)?;
    }
    Ok(())
}

async fn remove_files_quietly(paths: &[PathBuf]) {
    for p in paths {
        let _ = tokio::fs::remove_file(p).await;
    }
}

/// Resuelve una ruta relativa de media a un path absoluto bajo `media_dir`.
/// Rechaza traversal (`..`), absolutos, backslash, NUL y segmentos vacíos.
pub fn resolve_media_path(media_dir: &Path, rel: &str) -> Option<PathBuf> {
    if rel.is_empty() || rel.contains('\0') || rel.contains('\\') {
        return None;
    }
    let rel_path = Path::new(rel);
    if rel_path.is_absolute() {
        return None;
    }
    let mut clean = PathBuf::new();
    for comp in rel_path.components() {
        match comp {
            Component::Normal(seg) => clean.push(seg),
            Component::CurDir => {}
            // Prefix/RootDir/ParentDir => rechazo
            _ => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        return None;
    }
    let full = media_dir.join(&clean);
    // Defensa en profundidad: el path resultante debe quedar bajo media_dir.
    let base = media_dir.canonicalize().ok()?;
    let full_norm = normalize_under(&base, &clean)?;
    let _ = full;
    // Si el destino existe, canonicalizarlo (resuelve symlinks en el propio
    // fichero y en directorios intermedios) y exigir que siga bajo la base
    // canonicalizada; si escapa, rechazar. Si no existe aún, se devuelve la
    // ruta lógica normalizada (el caller confirmará ausencia -> 404).
    if let Ok(canon) = full_norm.canonicalize() {
        if canon.starts_with(&base) {
            return Some(canon);
        }
        return None;
    }
    Some(full_norm)
}

fn normalize_under(base: &Path, rel: &Path) -> Option<PathBuf> {
    let mut out = base.to_path_buf();
    for comp in rel.components() {
        match comp {
            Component::Normal(seg) => out.push(seg),
            Component::CurDir => {}
            _ => return None,
        }
    }
    // Asegura que sigue bajo base (comparación léxica tras normalizar componentes)
    if out.starts_with(base) {
        Some(out)
    } else {
        None
    }
}

/// Resultado de decodificar una imagen y generar sus miniaturas en memoria.
type DecodedImage = (Option<i64>, Option<i64>, Vec<(MediaVariant, Vec<u8>)>);

pub struct UploadInput {
    pub original_name: String,
    pub bytes: Vec<u8>,
    pub alt_text: Option<String>,
    pub caption: Option<String>,
}

pub async fn store_media(
    db: &Database,
    media_dir: &Path,
    allowed_mime_types: &str,
    thumbnail_widths: &str,
    input: UploadInput,
) -> AppResult<MediaFile> {
    validate_media_lengths(&input.original_name, &input.alt_text, &input.caption)?;
    let allowed = allowed_mime_set(allowed_mime_types);
    let sniffed = sniff_mime(&input.bytes)
        .ok_or_else(|| AppError::Validation("Tipo de contenido no reconocido".to_string()))?;
    if !allowed.contains(sniffed) {
        return Err(AppError::Validation(format!(
            "Tipo MIME no permitido: {}",
            sniffed
        )));
    }

    let sha = sha256_hex(&input.bytes);
    // Fast-path: dedup habitual sin tocar disco.
    if let Some(existing) = find_by_sha256(db, &sha).await? {
        return Ok(existing);
    }

    // Para imágenes, validar decodificación y obtener dimensiones ANTES de
    // escribir nada; las miniaturas también se generan en memoria antes de
    // cualquier escritura (un fallo aquí no deja huérfanos).
    let mut width: Option<i64> = None;
    let mut height: Option<i64> = None;
    let mut pending_variants: Vec<(MediaVariant, Vec<u8>)> = Vec::new();
    let id = Uuid::now_v7().to_string();
    let ext = ext_for_mime(sniffed);
    let now = chrono_now_parts();
    let rel_dir = format!("{:04}/{:02}", now.0, now.1);
    let filename = format!("{}/{}.{}", rel_dir, id, ext);
    if is_image_mime(sniffed) {
        let widths = match parse_thumbnail_widths(thumbnail_widths) {
            Ok(v) => v,
            Err(e) => {
                tracing::warn!(widths = thumbnail_widths, error = %e, "thumbnail_widths inválido en config; usando defaults");
                parse_thumbnail_widths("320,768,1280").unwrap_or_default()
            }
        };
        // Decodificación + miniaturas son CPU-bound: fuera del executor async.
        // Todo se genera en memoria antes de escribir nada a disco.
        let decode_bytes = input.bytes.clone();
        let id_c = id.clone();
        let rel_dir_c = rel_dir.clone();
        let (w, h, pending) = tokio::task::spawn_blocking(move || -> AppResult<DecodedImage> {
            let img = store_media_decode(&decode_bytes)?;
            let (iw, ih) = img.dimensions();
            let orig_w = img.width();
            let mut pending: Vec<(MediaVariant, Vec<u8>)> = Vec::new();
            for tw in widths {
                if tw >= orig_w {
                    continue;
                }
                let thumb = img.thumbnail(tw, u32::MAX);
                let (vw, vh) = thumb.dimensions();
                if vw == 0 || vh == 0 {
                    continue;
                }
                let vname = format!("{}_{}.webp", id_c, vw);
                let vrel = format!("{}/{}", rel_dir_c, vname);
                let mut buf = std::io::Cursor::new(Vec::new());
                thumb
                    .write_to(&mut buf, image::ImageFormat::WebP)
                    .map_err(|e| AppError::Internal(format!("Error generando miniatura: {}", e)))?;
                let vbytes = buf.into_inner();
                let vsize = vbytes.len() as u64;
                pending.push((
                    MediaVariant {
                        width: vw,
                        height: vh,
                        url: format!("/media/{}", vrel),
                        path: vrel,
                        size_bytes: vsize,
                    },
                    vbytes,
                ));
            }
            Ok((Some(iw as i64), Some(ih as i64), pending))
        })
        .await
        .map_err(|e| AppError::Internal(format!("Error en tarea de imagen: {}", e)))??;
        width = w;
        height = h;
        pending_variants = pending;
    }
    let variants: Vec<MediaVariant> = pending_variants.iter().map(|(m, _)| m.clone()).collect();

    let dir_path = media_dir.join(&rel_dir);
    tokio::fs::create_dir_all(&dir_path)
        .await
        .map_err(AppError::Io)?;

    // Escribir a temporales en el mismo directorio (mismo FS para rename).
    let orig_temp_name = format!(".{}.uploading", id);
    let orig_temp = dir_path.join(&orig_temp_name);
    let orig_final = media_dir.join(&filename);
    let mut temp_paths: Vec<PathBuf> = Vec::new();
    let mut final_paths: Vec<PathBuf> = Vec::new();
    // closure-like macro impossible; inline cleanup on each error below.
    if let Err(e) = tokio::fs::write(&orig_temp, &input.bytes).await {
        remove_files_quietly(&temp_paths).await;
        return Err(AppError::Io(e));
    }
    temp_paths.push(orig_temp.clone());
    final_paths.push(orig_final.clone());
    for (meta, bytes) in &pending_variants {
        let vfinal = media_dir.join(&meta.path);
        let vtemp = dir_path.join(format!(
            ".{}.uploading",
            meta.path.rsplit('/').next().unwrap_or("variant")
        ));
        if let Err(e) = tokio::fs::write(&vtemp, bytes).await {
            remove_files_quietly(&temp_paths).await;
            return Err(AppError::Io(e));
        }
        temp_paths.push(vtemp);
        final_paths.push(vfinal);
    }

    let variants_json = serde_json::to_string(&variants)?;
    let size = input.bytes.len() as i64;

    // Dedup ATÓMICA: el índice único parcial sobre sha256 arbitra la carrera.
    let inserted = sqlx::query(
        r#"INSERT INTO media_files
           (id, filename, original_name, mime_type, size_bytes, width, height, alt_text, caption, post_id, sha256, variants)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, NULL, ?, ?)
           ON CONFLICT(sha256) WHERE sha256 IS NOT NULL DO NOTHING
           RETURNING id, filename, original_name, mime_type, size_bytes, width, height, alt_text, caption, post_id, sha256, variants, created_at, updated_at"#,
    )
    .bind(&id)
    .bind(&filename)
    .bind(&input.original_name)
    .bind(sniffed)
    .bind(size)
    .bind(width)
    .bind(height)
    .bind(&input.alt_text)
    .bind(&input.caption)
    .bind(&sha)
    .bind(&variants_json)
    .fetch_optional(&db.write_pool)
    .await;

    let row = match inserted {
        Ok(Some(r)) => r,
        Ok(None) => {
            // Conflicto: ya existe (carrera). Borrar temporales y devolver existente.
            remove_files_quietly(&temp_paths).await;
            return match find_by_sha256(db, &sha).await? {
                Some(existing) => Ok(existing),
                None => Err(AppError::Internal(
                    "Conflicto de dedup sin fila existente".to_string(),
                )),
            };
        }
        Err(e) => {
            remove_files_quietly(&temp_paths).await;
            return Err(AppError::from(e));
        }
    };

    // INSERT ok: renombrar temporales a rutas finales.
    for (tmp, fin) in temp_paths.iter().zip(final_paths.iter()) {
        if let Err(e) = tokio::fs::rename(tmp, fin).await {
            // Limpieza total: finales ya renombrados + temporales restantes + fila.
            let mut cleanup: Vec<PathBuf> = final_paths.clone();
            cleanup.extend(temp_paths.iter().cloned());
            remove_files_quietly(&cleanup).await;
            let _ = sqlx::query("DELETE FROM media_files WHERE id = ?")
                .bind(&id)
                .execute(&db.write_pool)
                .await;
            return Err(AppError::Io(e));
        }
    }

    Ok(row_to_media_file(&row))
}

/// Dimensiones y asignación máximas aceptadas al decodificar imágenes
/// subidas: acota el coste de un fichero hostil (bombas de descompresión).
pub const MAX_IMAGE_DIMENSION: u32 = 16384;
pub const MAX_DECODE_ALLOC_BYTES: u64 = 512 * 1024 * 1024;

fn store_media_decode(bytes: &[u8]) -> AppResult<image::DynamicImage> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| AppError::Validation(format!("Imagen no válida: {}", e)))?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_IMAGE_DIMENSION);
    limits.max_image_height = Some(MAX_IMAGE_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC_BYTES);
    let mut reader = reader;
    reader.limits(limits);
    let img = reader
        .decode()
        .map_err(|e| AppError::Validation(format!("Imagen no válida: {}", e)))?;
    // Backstop: ningún decodificador debería superar los límites anteriores.
    let (w, h) = img.dimensions();
    if w > MAX_IMAGE_DIMENSION || h > MAX_IMAGE_DIMENSION {
        return Err(AppError::Validation(format!(
            "Imagen demasiado grande: {}x{} (máx {}px)",
            w, h, MAX_IMAGE_DIMENSION
        )));
    }
    Ok(img)
}

async fn find_by_sha256(db: &Database, sha: &str) -> AppResult<Option<MediaFile>> {
    let row = sqlx::query(
        "SELECT id, filename, original_name, mime_type, size_bytes, width, height, alt_text, caption, post_id, sha256, variants, created_at, updated_at FROM media_files WHERE sha256 = ? LIMIT 1",
    )
    .bind(sha)
    .fetch_optional(&db.read_pool)
    .await?;
    Ok(row.map(|r| row_to_media_file(&r)))
}

fn row_to_media_file(row: &sqlx::sqlite::SqliteRow) -> MediaFile {
    MediaFile {
        id: row.get("id"),
        filename: row.get("filename"),
        original_name: row.get("original_name"),
        mime_type: row.get("mime_type"),
        size_bytes: row.get("size_bytes"),
        width: row.get("width"),
        height: row.get("height"),
        alt_text: row.get("alt_text"),
        caption: row.get("caption"),
        post_id: row.get("post_id"),
        sha256: row.get("sha256"),
        variants: row.get("variants"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

fn chrono_now_parts() -> (i32, u32) {
    // UTC sin depender de chrono agregando solo para esto: derivamos de SystemTime.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Algoritmo civil (Howard Hinnant) para fecha UTC desde días epoch.
    let days = (now / 86400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    let _ = d;
    (year as i32, m as u32)
}

const MEDIA_COLUMNS: &str = "id, filename, original_name, mime_type, size_bytes, width, height, alt_text, caption, post_id, sha256, variants, created_at, updated_at";

/// Obtiene un media por id; `404` estable si no existe.
pub async fn get_media_file(db: &Database, id: &str) -> AppResult<MediaFile> {
    let sql = format!("SELECT {MEDIA_COLUMNS} FROM media_files WHERE id = ?");
    let row = sqlx::query(&sql)
        .bind(id)
        .fetch_optional(&db.read_pool)
        .await?;
    match row {
        Some(r) => Ok(row_to_media_file(&r)),
        None => Err(AppError::NotFound(format!("media {id} no encontrado"))),
    }
}

/// Lista media paginada (created_at DESC, id DESC). Devuelve (items, total).
pub async fn list_media_files(
    db: &Database,
    limit: i64,
    offset: i64,
) -> AppResult<(Vec<MediaFile>, i64)> {
    let limit = if limit <= 0 { 20 } else { limit };
    let offset = offset.max(0);
    let total_row = sqlx::query("SELECT COUNT(*) as c FROM media_files")
        .fetch_one(&db.read_pool)
        .await?;
    let total: i64 = total_row.get("c");
    let sql = format!(
        "SELECT {MEDIA_COLUMNS} FROM media_files ORDER BY created_at DESC, id DESC LIMIT ? OFFSET ?"
    );
    let rows = sqlx::query(&sql)
        .bind(limit)
        .bind(offset)
        .fetch_all(&db.read_pool)
        .await?;
    Ok((rows.iter().map(row_to_media_file).collect(), total))
}

/// Actualiza alt_text/caption y `updated_at`; devuelve la fila actualizada.
pub async fn update_media_file(
    db: &Database,
    id: &str,
    alt_text: &Option<String>,
    caption: &Option<String>,
) -> AppResult<MediaFile> {
    if let Some(v) = alt_text {
        check_len("alt_text", v, MAX_ALT_TEXT_CHARS)?;
    }
    if let Some(v) = caption {
        check_len("caption", v, MAX_CAPTION_CHARS)?;
    }
    let result = sqlx::query(
        "UPDATE media_files SET alt_text = ?, caption = ?, updated_at = datetime('now') WHERE id = ?",
    )
    .bind(alt_text)
    .bind(caption)
    .bind(id)
    .execute(&db.write_pool)
    .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("media {id} no encontrado")));
    }
    get_media_file(db, id).await
}

/// Borra el original y todas las variantes del disco (best-effort).
/// Las rutas se resuelven dentro de `media_dir` (anti-traversal); los
/// ficheros ya ausentes se ignoran.
///
/// Orden de borrado (F9): PRIMERO disco y DESPUÉS la fila (ver
/// `delete_media`). Si el borrado de la fila fallara quedarían filas sin
/// fichero (404 al servir, recuperable); al revés quedarían huérfanos en
/// disco sin referencia en BD (peor: invisibles y permanentes). Por eso el
/// orden es disco -> fila, consistente con el handler.
pub async fn delete_media_files_on_disk(media_dir: &Path, file: &MediaFile) {
    let mut rels: Vec<String> = vec![file.filename.clone()];
    let variants: Vec<MediaVariant> = serde_json::from_str(&file.variants).unwrap_or_default();
    rels.extend(variants.into_iter().map(|v| v.path));
    for rel in rels {
        match resolve_media_path(media_dir, &rel) {
            Some(path) => {
                if let Err(e) = tokio::fs::remove_file(&path).await {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        tracing::warn!(path = %path.display(), error = %e, "no se pudo borrar fichero de media");
                    }
                }
            }
            None => {
                tracing::warn!(rel, "ruta de media no resoluble al borrar; se omite");
            }
        }
    }
}

/// Borra la fila de un media (la FK deja `featured_media_id` a NULL en posts).
pub async fn delete_media_row(db: &Database, id: &str) -> AppResult<()> {
    let result = sqlx::query("DELETE FROM media_files WHERE id = ?")
        .bind(id)
        .execute(&db.write_pool)
        .await?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound(format!("media {id} no encontrado")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use image::{ImageBuffer, Rgba};

    fn make_png(w: u32, h: u32) -> Vec<u8> {
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(w, h, Rgba([120, 80, 200, 255]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
        buf.into_inner()
    }

    #[tokio::test]
    async fn store_png_creates_original_and_variants() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("t.db");
        let db = Database::new(&db_path).await.unwrap();
        db.migrate().await.unwrap();
        let media_dir = dir.path().join("media");
        std::fs::create_dir_all(&media_dir).unwrap();
        let bytes = make_png(800, 600);
        let file = store_media(
            &db,
            &media_dir,
            "image/png",
            "320,768,1280",
            UploadInput {
                original_name: "test.png".to_string(),
                bytes: bytes.clone(),
                alt_text: Some("alt".to_string()),
                caption: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(file.mime_type, "image/png");
        assert_eq!(file.width, Some(800));
        assert_eq!(file.height, Some(600));
        assert!(media_dir.join(&file.filename).exists());
        let variants: Vec<MediaVariant> = serde_json::from_str(&file.variants).unwrap();
        // 800px ancho: se generan 320 y 768 (< 800), 1280 no.
        assert_eq!(variants.len(), 2);
        assert_eq!(variants[0].width, 320);
        assert_eq!(variants[1].width, 768);
        assert!(media_dir.join(&variants[0].path).exists());
        let _ = bytes;
    }

    #[tokio::test]
    async fn store_dedup_single_row() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("t.db");
        let db = Database::new(&db_path).await.unwrap();
        db.migrate().await.unwrap();
        let media_dir = dir.path().join("media");
        std::fs::create_dir_all(&media_dir).unwrap();
        let bytes = make_png(100, 80);
        for _ in 0..2 {
            store_media(
                &db,
                &media_dir,
                "image/png",
                "320",
                UploadInput {
                    original_name: "a.png".to_string(),
                    bytes: bytes.clone(),
                    alt_text: None,
                    caption: None,
                },
            )
            .await
            .unwrap();
        }
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM media_files")
            .fetch_one(&db.read_pool)
            .await
            .unwrap();
        assert_eq!(n, 1);
    }

    #[tokio::test]
    async fn store_zip_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("t.db");
        let db = Database::new(&db_path).await.unwrap();
        db.migrate().await.unwrap();
        let media_dir = dir.path().join("media");
        std::fs::create_dir_all(&media_dir).unwrap();
        let res = store_media(
            &db,
            &media_dir,
            "image/png",
            "320",
            UploadInput {
                original_name: "fake.png".to_string(),
                bytes: b"PK\x03\x04zipcontent".to_vec(),
                alt_text: None,
                caption: None,
            },
        )
        .await;
        assert!(res.is_err());
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM media_files")
            .fetch_one(&db.read_pool)
            .await
            .unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn parse_thumbnail_widths_strict() {
        assert_eq!(parse_thumbnail_widths("320,768").unwrap(), vec![320, 768]);
        assert!(parse_thumbnail_widths("abc,-1,0").is_err());
        assert!(parse_thumbnail_widths("").is_err());
        assert!(parse_thumbnail_widths("0").is_err());
        assert!(parse_thumbnail_widths("320,,768").is_err());
        assert!(parse_thumbnail_widths("320,").is_err());
        assert!(parse_thumbnail_widths("-5").is_err());
    }

    #[test]
    fn sniff_png() {
        assert_eq!(sniff_mime(b"\x89PNG\r\n\x1a\nrest"), Some("image/png"));
    }
    #[test]
    fn sniff_zip_is_none() {
        assert_eq!(sniff_mime(b"PK\x03\x04rest"), None);
    }
    #[test]
    fn resolve_traversal_blocked() {
        let dir = std::env::temp_dir();
        assert!(resolve_media_path(&dir, "../Cargo.toml").is_none());
        assert!(resolve_media_path(&dir, "/etc/passwd").is_none());
        assert!(resolve_media_path(&dir, "2026/12/a.png\0").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn resolve_symlink_escape_blocked() {
        let dir = tempfile::tempdir().unwrap();
        let media_dir = dir.path().join("media");
        std::fs::create_dir_all(&media_dir).unwrap();
        let outside = dir.path().join("secret.png");
        std::fs::write(&outside, b"secret").unwrap();
        std::os::unix::fs::symlink(&outside, media_dir.join("escape.png")).unwrap();
        assert!(
            resolve_media_path(&media_dir, "escape.png").is_none(),
            "symlink que escapa de media_dir debe rechazarse"
        );
        // Fichero legítimo dentro de media_dir sí resuelve.
        std::fs::write(media_dir.join("ok.png"), b"x").unwrap();
        assert!(resolve_media_path(&media_dir, "ok.png").is_some());
    }

    fn count_files(p: &std::path::Path) -> usize {
        let mut n = 0;
        if let Ok(entries) = std::fs::read_dir(p) {
            for e in entries.flatten() {
                let path = e.path();
                if path.is_dir() {
                    n += count_files(&path);
                } else if path.is_file() {
                    n += 1;
                }
            }
        }
        n
    }

    #[tokio::test]
    async fn store_dedup_conflict_when_row_inserted_first_returns_existing_no_orphans() {
        // Simula conflicto de unicidad: la fila (mismo sha256) se inserta
        // antes de llamar a store_media, de modo que el insert atómico no
        // debe crear ficheros ni fila nueva.
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("t.db");
        let db = Database::new(&db_path).await.unwrap();
        db.migrate().await.unwrap();
        let media_dir = dir.path().join("media");
        std::fs::create_dir_all(&media_dir).unwrap();
        let bytes = make_png(800, 600);
        let sha = sha256_hex(&bytes);
        let now = "2026-01-01 00:00:00";
        // Pre-insertar la fila "ganadora" con el mismo sha256.
        sqlx::query(
            "INSERT INTO media_files (id, filename, original_name, mime_type, size_bytes, width, height, alt_text, caption, post_id, sha256, variants, created_at, updated_at) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
        )
        .bind("existing-id")
        .bind("2026/01/existing.png")
        .bind("orig.png")
        .bind("image/png")
        .bind(bytes.len() as i64)
        .bind(800i64)
        .bind(600i64)
        .bind(None::<String>)
        .bind(None::<String>)
        .bind(None::<String>) // post_id
        .bind(&sha)
        .bind("[]")
        .bind(now)
        .bind(now)
        .execute(&db.write_pool)
        .await
        .unwrap();

        let out = store_media(
            &db,
            &media_dir,
            "image/png",
            "320,768,1280",
            UploadInput {
                original_name: "dup.png".to_string(),
                bytes: bytes.clone(),
                alt_text: None,
                caption: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(out.id, "existing-id", "debe devolver la fila existente");
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM media_files")
            .fetch_one(&db.read_pool)
            .await
            .unwrap();
        assert_eq!(n, 1, "una sola fila");
        // No se debe haber escrito ningún fichero (el original/variantes del
        // segundo intento no deben quedar en disco).
        assert_eq!(count_files(&media_dir), 0, "sin ficheros huérfanos");
    }

    #[tokio::test]
    async fn store_insert_failure_leaves_no_files_and_no_rows() {
        // Fuerza un fallo en el INSERT (trigger) tras generar el contenido en
        // memoria; store_media debe limpiar temporales y no dejar filas.
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("t.db");
        let db = Database::new(&db_path).await.unwrap();
        db.migrate().await.unwrap();
        sqlx::query(
            "CREATE TRIGGER fail_media_insert BEFORE INSERT ON media_files BEGIN SELECT RAISE(ABORT,'boom'); END;",
        )
        .execute(&db.write_pool)
        .await
        .unwrap();
        let media_dir = dir.path().join("media");
        std::fs::create_dir_all(&media_dir).unwrap();
        let bytes = make_png(800, 600);
        let res = store_media(
            &db,
            &media_dir,
            "image/png",
            "320,768,1280",
            UploadInput {
                original_name: "x.png".to_string(),
                bytes,
                alt_text: None,
                caption: None,
            },
        )
        .await;
        assert!(res.is_err(), "el insert debe fallar por el trigger");
        let (n,): (i64,) = sqlx::query_as("SELECT COUNT(*) FROM media_files")
            .fetch_one(&db.read_pool)
            .await
            .unwrap();
        assert_eq!(n, 0, "sin filas");
        assert_eq!(
            count_files(&media_dir),
            0,
            "sin ficheros huérfanos/temporales"
        );
    }
}
