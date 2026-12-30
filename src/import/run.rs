//! Orquestador de la importación WordPress (subcomando `skribo import wordpress`).
//!
//! Encadena: parseo WXR -> conversión de contenido -> medios -> persistencia
//! de posts (con términos y redirecciones). Los errores por ítem se registran
//! en el reporte y no abortan el resto de la importación (tarea 9.3). Con
//! `dry_run` se analiza sin escribir: la transacción de posts se revierte
//! (rollback), no se copian medios, pero sí se resuelven los adjuntos para
//! reportar los que se importarían y los ausentes.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context};

use crate::db::Database;
use crate::import::content::convert_wordpress_html;
use crate::import::media::{
    self, MediaImportConfig, MediaImportOutcome, MissingMedia, REASON_MEDIA_DIR_NOT_PROVIDED,
    REASON_NOT_FOUND,
};
use crate::import::persist::{
    persist_comments_tx, persist_post_tx_impl_public, PersistOutcome, SkippedItem,
};
use crate::import::wxr::parse_wxr_file;
use crate::import::{ImportError, ImportOptions, WxrComment, WxrItem};

/// Tamaño máximo de lote para acotar el working set post-parseo.
///
/// El parser WXR (`parse_wxr_file`) materializa la lista completa de ítems
/// (limitación documentada: no es un iterador puro). El procesamiento
/// (importación de medios + conversión + persistencia) se hace drenando en
/// trozos de este tamaño para no retener temporales de todos los ítems a la vez.
const IMPORT_CHUNK_SIZE: usize = 100;

pub use super::persist::ItemError;

/// Reporte final de una importación (tarea 9.2).
#[derive(Debug, Clone, Default)]
pub struct ImportReport {
    /// `true` si la ejecución fue en modo dry-run (sin escrituras).
    pub dry_run: bool,
    /// Episodios/pages creados (en dry-run: los que se crearían).
    pub items_imported: usize,
    /// Episodios/pages ya importados previamente (idempotencia).
    pub items_already_imported: usize,
    /// Medios nuevos almacenados en `media_files`.
    pub media_imported: usize,
    /// Adjuntos reutilizados por dedup `sha256`.
    pub media_skipped: usize,
    /// Adjuntos no resueltos (ausentes en disco o rechazados); el post
    /// asociado se importa igualmente.
    pub media_missing: Vec<MissingMedia>,
    /// Términos nuevos creados en `terms`.
    pub terms_created: usize,
    /// Redirecciones 301 nuevas insertadas en `redirects`.
    pub redirects_created: usize,
    /// Comments nuevos insertados en `comments`.
    pub comments_created: usize,
    /// Comments omitidos (trash `post-trashed` o ya existentes: idempotencia).
    pub comments_skipped: usize,
    /// Errores por comment (episode_id sin resolver, insert falló, ...).
    pub comments_errors: Vec<ItemError>,
    /// Ítems omitidos con motivo (papelera, colisión de slug, ...).
    pub skipped: Vec<SkippedItem>,
    /// Errores por ítem (slug inválido, conversión, ...).
    pub errors: Vec<ItemError>,
}

fn external_id_for(item: &WxrItem) -> String {
    format!("wp:{}", item.post_id.trim())
}

/// Resuelve la entrada (`--input`): fichero WXR o directorio con `.wxr`/`.xml`.
///
/// Devuelve error (sin escribir nada) si la ruta no existe o no contiene
/// ningún fichero importable.
fn resolve_input_files(input: &Path) -> anyhow::Result<Vec<PathBuf>> {
    if !input.exists() {
        bail!("la entrada no existe: {}", input.display());
    }
    if input.is_file() {
        return Ok(vec![input.to_path_buf()]);
    }
    if input.is_dir() {
        let mut files: Vec<PathBuf> = std::fs::read_dir(input)
            .with_context(|| format!("no se pudo leer el directorio {}", input.display()))?
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|p| {
                p.is_file()
                    && matches!(
                        p.extension()
                            .and_then(|e| e.to_str())
                            .map(|e| e.to_ascii_lowercase())
                            .as_deref(),
                        Some("wxr") | Some("xml")
                    )
            })
            .collect();
        files.sort();
        if files.is_empty() {
            bail!(
                "no se encontró ningún fichero .wxr/.xml en {}",
                input.display()
            );
        }
        return Ok(files);
    }
    bail!(
        "la entrada no es un fichero ni un directorio: {}",
        input.display()
    );
}

/// Carga el mapa opcional de tipos custom (`--map`, JSON `{ "wp": "skribo" }`).
fn load_custom_map(map_path: Option<&Path>) -> anyhow::Result<HashMap<String, String>> {
    let Some(path) = map_path else {
        return Ok(HashMap::new());
    };
    let bytes = std::fs::read(path).map_err(|source| ImportError::ReadInput {
        path: path.to_path_buf(),
        source,
    })?;
    let map: HashMap<String, String> =
        serde_json::from_slice(&bytes).map_err(|source| ImportError::InvalidMap {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(map)
}

/// Núcleo canónico de orquestación de la importación.
///
/// Implementa en un único lugar: importación de medios + persistencia por ítem
/// en transacción + contabilidad + política "error por ítem NO aborta el resto"
/// (se registra en el reporte y se continúa) + dry-run con rollback.
///
/// Los ítems se drenan en lotes acotados de [`IMPORT_CHUNK_SIZE`] para limitar
/// el working set post-parseo (el parser WXR materializa la lista completa;
/// limitación documentada, no se reescribe `wxr.rs`).
pub async fn import_items(
    db: &Database,
    items: impl IntoIterator<Item = WxrItem>,
    custom_map: &HashMap<String, String>,
    media_config: Option<&MediaImportConfig>,
    dry_run: bool,
) -> anyhow::Result<ImportReport> {
    import_items_impl(
        db,
        items,
        custom_map,
        media_config,
        dry_run,
        convert_wordpress_html,
    )
    .await
}

async fn import_items_impl<F>(
    db: &Database,
    items: impl IntoIterator<Item = WxrItem>,
    custom_map: &HashMap<String, String>,
    media_config: Option<&MediaImportConfig>,
    dry_run: bool,
    convert: F,
) -> anyhow::Result<ImportReport>
where
    F: Fn(&str) -> Result<crate::import::content::ConvertedContent, crate::import::ImportError>,
{
    // El parser ya materializa todos los ítems; se conserva la lista para la
    // fase de medios (la destacada puede referenciar un adjunto posterior).
    // La fase de posts drena en lotes acotados (ver IMPORT_CHUNK_SIZE).
    let mut items: Vec<WxrItem> = items.into_iter().collect();
    // Recolectamos los comments del lote (antes del drenado).
    let items_comments: Vec<WxrComment> = items.iter().flat_map(|it| it.comments.clone()).collect();
    let mut report = ImportReport {
        dry_run,
        ..ImportReport::default()
    };

    // 1) Medios: con ejecución real importa adjuntos y construye el mapa
    //    wp_post_id -> media_file_id para resolver featured_media_id. En
    //    dry-run solo resuelve (existencia confinada por basename, sin copiar
    //    ni escribir) y puebla los contadores: presentes contarían como
    //    importados (los repetidos, reutilizados) y ausentes como avisos.
    let mut attachment_media: HashMap<String, String> = HashMap::new();
    if let Some(media_config) = media_config {
        if dry_run {
            let mut seen: HashSet<String> = HashSet::new();
            for item in &items {
                let Some(url) = item
                    .attachment_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                if media::resolve_attachment(&media_config.source_dir, url)
                    .await
                    .is_some()
                {
                    if seen.insert(url.to_string()) {
                        report.media_imported += 1;
                    } else {
                        report.media_skipped += 1;
                    }
                } else {
                    report.media_missing.push(MissingMedia {
                        external_id: external_id_for(item),
                        reference: url.to_string(),
                        basename: media::basename_from_url(url),
                        reason: REASON_NOT_FOUND.to_string(),
                    });
                }
            }
        } else {
            for item in &items {
                let Some(url) = item
                    .attachment_url
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                else {
                    continue;
                };
                let outcome = media::import_attachment(db, media_config, url).await?;
                match outcome {
                    MediaImportOutcome::Imported(file) => {
                        attachment_media.insert(item.post_id.trim().to_string(), file.id);
                        report.media_imported += 1;
                    }
                    MediaImportOutcome::AlreadyPresent(file) => {
                        attachment_media.insert(item.post_id.trim().to_string(), file.id);
                        report.media_skipped += 1;
                    }
                    MediaImportOutcome::Missing {
                        reference,
                        basename,
                    } => {
                        report.media_missing.push(MissingMedia {
                            external_id: external_id_for(item),
                            reference,
                            basename,
                            reason: REASON_NOT_FOUND.to_string(),
                        });
                    }
                    MediaImportOutcome::Failed { reference, reason } => {
                        report.media_missing.push(MissingMedia {
                            external_id: external_id_for(item),
                            reference,
                            basename: media::basename_from_url(url),
                            reason,
                        });
                    }
                }
            }
        }
    } else {
        // Sin media_dir: los adjuntos referenciados se reportan ausentes con
        // el motivo distintivo (también en dry-run).
        for item in &items {
            let Some(url) = item
                .attachment_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            else {
                continue;
            };
            report.media_missing.push(MissingMedia {
                external_id: external_id_for(item),
                reference: url.to_string(),
                basename: media::basename_from_url(url),
                reason: REASON_MEDIA_DIR_NOT_PROVIDED.to_string(),
            });
        }
    }

    // Index del tutorial del lote: wp:post_id -> slug de la serie del tutorial.
    // Se usa para resolver la jerarquía `capitulo → tutorial` (por post_parent,
    // por el postmeta tutorial-id, o por el link del tutorial).
    let tutorials: HashMap<String, String> = items
        .iter()
        .filter(|item| item.post_type.trim().to_lowercase() == "tutorial")
        .map(|item| {
            (
                item.post_id.trim().to_string(),
                item.slug.trim().to_lowercase(),
            )
        })
        .collect();

    // 2) Posts/términos/redirects en una única transacción. En dry-run se
    //    hace rollback explícito para no escribir nada.
    let mut tx = db.write_pool.begin().await?;
    // episode_map: wp:post_id -> episode.id, para persist_comments. Se puebla
    // con los episodios se crean o los ya importados.
    let mut episode_map: HashMap<String, i64> = HashMap::new();
    while !items.is_empty() {
        /// Extrae la ruta legacy de una URL absoluta de WordPress
        /// (`https://host/wp-content/uploads/2026/12/f.jpg` →
        /// `/wp-content/uploads/2026/12/f.jpg`); `None` si no pertenece a
        /// `wp-content/uploads`.
        fn legacy_uploads_path(url: &str) -> Option<String> {
            let rest = url.split_once("://").map_or(url, |(_, r)| r);
            let path = rest.get(rest.find('/')?..)?;
            path.starts_with("/wp-content/uploads/")
                .then(|| path.to_string())
        }

        // wp_post_id → URL legacy de imagen destacada (paridad atareao.es): se
        // prefiere la variante «post-thumbnail» de _wp_attachment_metadata; si no,
        // la attachment_url original del adjunto.
        let mut attachment_feature: HashMap<String, String> = HashMap::new();
        for att in items
            .iter()
            .filter(|i| i.post_type.trim().to_lowercase() == "attachment")
        {
            let Some(url) = att
                .attachment_url
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .and_then(legacy_uploads_path)
            else {
                continue;
            };
            let variant = att
                .postmeta
                .iter()
                .find(|m| m.key == "_wp_attachment_metadata")
                .and_then(|m| serde_json::from_str::<serde_json::Value>(&m.value).ok())
                .and_then(|v| {
                    v.get("sizes")?
                        .get("post-thumbnail")?
                        .get("file")?
                        .as_str()
                        .map(str::to_string)
                });
            let feature = match variant {
                Some(v) => match url.rfind('/') {
                    Some(i) => format!("{}{v}", &url[..i + 1]),
                    None => url.clone(),
                },
                None => url,
            };
            attachment_feature.insert(att.post_id.trim().to_string(), feature);
        }

        let drain_to = items.len().min(IMPORT_CHUNK_SIZE);
        let chunk: Vec<WxrItem> = items.drain(..drain_to).collect();
        for item in &chunk {
            let external_id = external_id_for(item);
            let converted = match convert(&item.content_html_raw) {
                Ok(c) => c,
                Err(err) => {
                    // Error aislado de conversión: se registra y se continúa.
                    report.errors.push(ItemError {
                        external_id,
                        reason: err.to_string(),
                    });
                    continue;
                }
            };
            let featured_media_id = item
                .thumbnail_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .and_then(|tid| attachment_media.get(tid).cloned());

            // Imagen destacada del episodio (podcast): URL legacy del adjunto
            // thumbnail (variante post-thumbnail si el WXR la trae).
            let featured_image_url = if item.post_type.trim().to_lowercase() == "podcast" {
                item.thumbnail_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .and_then(|tid| attachment_feature.get(tid).cloned())
            } else {
                None
            };

            match persist_post_tx_impl_public(
                &mut tx,
                item,
                &converted,
                custom_map,
                featured_media_id,
                featured_image_url.as_deref(),
                &tutorials,
            )
            .await
            {
                Ok((outcome, terms_created, redirect_created)) => {
                    report.terms_created += terms_created;
                    if redirect_created {
                        report.redirects_created += 1;
                    }
                    match outcome {
                        PersistOutcome::Created { id, .. } => {
                            report.items_imported += 1;
                            episode_map.insert(item.post_id.trim().to_string(), id);
                        }
                        PersistOutcome::AlreadyImported { id, .. } => {
                            report.items_already_imported += 1;
                            episode_map.insert(item.post_id.trim().to_string(), id);
                        }
                        PersistOutcome::Skipped {
                            external_id,
                            reason,
                        } => report.skipped.push(SkippedItem {
                            external_id,
                            reason,
                        }),
                    }
                }
                Err(err) => {
                    // Error aislado de ítem (p. ej. slug inválido): se registra y
                    // se continúa con el resto. La transacción sigue viva.
                    report.errors.push(ItemError {
                        external_id,
                        reason: err.to_string(),
                    });
                }
            }
        }
        // `chunk` se suelta aquí, liberando content_html_raw de este lote.
    }

    // 3) Comments: tras de persistir los episodios, inserta los comments del
    //    lote en la tabla `comments` (idempotente). El episode_map mapea el
    //    wp:post_id del ítem commentado al episode.id.
    if !dry_run && !items_comments.is_empty() {
        let (created, skipped, errors) =
            persist_comments_tx(&mut tx, &items_comments, &episode_map).await?;
        report.comments_created += created;
        report.comments_skipped += skipped;
        report.comments_errors.extend(errors);
    }

    if dry_run {
        tx.rollback().await?;
    } else {
        tx.commit().await?;
    }

    Ok(report)
}

/// Ejecuta la importación completa y devuelve el reporte.
///
/// Orden: resolver entrada y mapa -> parsear WXR -> delegar en
/// [`import_items`] (núcleo canónico). Un error fatal previo a la
/// escritura (entrada inexistente, WXR ilegible, mapa inválido) aborta
/// con `Err`; los errores por ítem se acumulan en [`ImportReport::errors`].
pub async fn run_import(
    db: &Database,
    opts: &ImportOptions,
    target_media_dir: &Path,
) -> anyhow::Result<ImportReport> {
    let files = resolve_input_files(&opts.input)?;
    let custom_map = load_custom_map(opts.map.as_deref())?;

    let mut items: Vec<WxrItem> = Vec::new();
    for file in &files {
        let mut parsed = parse_wxr_file(file)
            .with_context(|| format!("no se pudo parsear el WXR {}", file.display()))?;
        items.append(&mut parsed);
    }

    let media_config = opts.media_dir.as_ref().map(|source_dir| {
        MediaImportConfig::new(source_dir.clone(), target_media_dir.to_path_buf())
    });

    import_items(db, items, &custom_map, media_config.as_ref(), opts.dry_run).await
}

/// Formatea el reporte para stdout (una línea por contador y detalle de
/// omitidos/errores/medios ausentes).
pub fn format_report(report: &ImportReport) -> String {
    let mut out = String::new();
    if report.dry_run {
        out.push_str("Modo: dry-run (sin escrituras)\n");
    }
    out.push_str(&format!(
        "Episodios/Páginas importados: {}\n",
        report.items_imported
    ));
    out.push_str(&format!(
        "Episodios/Páginas ya importados: {}\n",
        report.items_already_imported
    ));
    out.push_str(&format!("Medios importados: {}\n", report.media_imported));
    out.push_str(&format!("Medios reutilizados: {}\n", report.media_skipped));
    out.push_str(&format!("Términos creados: {}\n", report.terms_created));
    out.push_str(&format!(
        "Redirecciones creadas: {}\n",
        report.redirects_created
    ));
    out.push_str(&format!(
        "Comentarios creados: {}\n",
        report.comments_created
    ));
    out.push_str(&format!(
        "Comentarios omitidos: {}\n",
        report.comments_skipped
    ));
    out.push_str(&format!(
        "Comentarios errores: {}\n",
        report.comments_errors.len()
    ));
    for err in &report.comments_errors {
        out.push_str(&format!("  - {}: {}\n", err.external_id, err.reason));
    }
    out.push_str(&format!("Omitidos: {}\n", report.skipped.len()));
    for item in &report.skipped {
        out.push_str(&format!("  - {}: {}\n", item.external_id, item.reason));
    }
    out.push_str(&format!("Errores: {}\n", report.errors.len()));
    for err in &report.errors {
        out.push_str(&format!("  - {}: {}\n", err.external_id, err.reason));
    }
    out.push_str(&format!(
        "Medios ausentes: {}\n",
        report.media_missing.len()
    ));
    for miss in &report.media_missing {
        out.push_str(&format!(
            "  - {}: {} ({})\n",
            miss.external_id, miss.reference, miss.reason
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgba};
    use sqlx::Row;

    fn make_png(w: u32, h: u32) -> Vec<u8> {
        let img: ImageBuffer<Rgba<u8>, Vec<u8>> =
            ImageBuffer::from_pixel(w, h, Rgba([120, 80, 200, 255]));
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png)
            .expect("png válido");
        buf.into_inner()
    }

    struct Fx {
        db: Database,
        dir: tempfile::TempDir,
        uploads: PathBuf,
        target: PathBuf,
    }

    async fn fx() -> Fx {
        let dir = tempfile::tempdir().expect("tempdir");
        let db_path = dir.path().join("skribo.db");
        let db = Database::new(&db_path).await.expect("db");
        db.migrate().await.expect("migraciones");
        let uploads = dir.path().join("uploads");
        std::fs::create_dir_all(&uploads).expect("uploads");
        std::fs::write(uploads.join("foto.png"), make_png(64, 48)).expect("foto.png");
        let target = dir.path().join("media");
        std::fs::create_dir_all(&target).expect("media");
        Fx {
            db,
            dir,
            uploads,
            target,
        }
    }

    fn full_wxr_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/full.wxr")
    }

    fn opts(input: PathBuf, uploads: &Path) -> ImportOptions {
        ImportOptions {
            input,
            media_dir: Some(uploads.to_path_buf()),
            map: None,
            dry_run: false,
        }
    }

    async fn count(db: &Database, table: &str) -> i64 {
        let sql = format!("SELECT COUNT(*) AS n FROM {table}");
        let row = sqlx::query(&sql)
            .fetch_one(&db.read_pool)
            .await
            .expect("conteo");
        row.get::<i64, _>("n")
    }

    /// Escribe un WXR mínimo con los ítems dados y devuelve su ruta.
    fn write_wxr(dir: &Path, items_xml: &str) -> PathBuf {
        let path = dir.join("export.wxr");
        let xml = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <rss version=\"2.0\" xmlns:content=\"http://purl.org/rss/1.0/modules/content/\" \
             xmlns:wp=\"http://wordpress.org/export/1.2/\">\n<channel>\n{items_xml}\n</channel>\n</rss>\n"
        );
        std::fs::write(&path, xml).expect("wxr");
        path
    }

    fn item_xml(id: &str, post_type: &str, slug: &str, status: &str) -> String {
        format!(
            "<item><title>Ítem {id}</title>\
             <link>https://wp.example/{slug}/</link>\
             <content:encoded><![CDATA[<p>Contenido {id}.</p>]]></content:encoded>\
             <wp:post_name>{slug}</wp:post_name><wp:status>{status}</wp:status>\
             <wp:post_type>{post_type}</wp:post_type><wp:post_id>{id}</wp:post_id>\
             <wp:post_date>2020-03-01 10:00:00</wp:post_date></item>"
        )
    }

    #[tokio::test]
    async fn dry_run_no_escribe_en_bd() {
        let fx = fx().await;
        let mut options = opts(full_wxr_path(), &fx.uploads);
        options.dry_run = true;

        let report = run_import(&fx.db, &options, &fx.target)
            .await
            .expect("dry-run debe analizar sin error");

        assert!(report.dry_run);
        assert_eq!(report.items_imported, 2, "contaría los 2 posts válidos");
        assert_eq!(count(&fx.db, "posts").await, 0, "dry-run no escribe posts");
        assert_eq!(count(&fx.db, "terms").await, 0);
        assert_eq!(count(&fx.db, "redirects").await, 0);
        assert_eq!(count(&fx.db, "media_files").await, 0);
    }

    #[tokio::test]
    async fn dry_run_con_media_dir_reporta_medios_sin_copiar() {
        let fx = fx().await;
        let items = format!(
            "{}{}",
            r#"<item><title>foto.png</title><link>https://wp.example/?attachment_id=201</link><wp:post_name>foto</wp:post_name><wp:status>inherit</wp:status><wp:post_type>attachment</wp:post_type><wp:post_id>201</wp:post_id><wp:post_date>2020-03-01 10:00:00</wp:post_date><wp:attachment_url>https://wp.example/wp-content/uploads/foto.png</wp:attachment_url></item>"#,
            r#"<item><title>no.png</title><link>https://wp.example/?attachment_id=202</link><wp:post_name>no</wp:post_name><wp:status>inherit</wp:status><wp:post_type>attachment</wp:post_type><wp:post_id>202</wp:post_id><wp:post_date>2020-03-01 10:00:00</wp:post_date><wp:attachment_url>https://wp.example/wp-content/uploads/no.png</wp:attachment_url></item>"#
        );
        let input = write_wxr(fx.dir.path(), &items);
        let options = ImportOptions {
            input,
            media_dir: Some(fx.uploads.clone()),
            map: None,
            dry_run: true,
        };

        let report = run_import(&fx.db, &options, &fx.target)
            .await
            .expect("dry-run");

        assert!(report.dry_run);
        assert_eq!(report.media_imported, 1, "se resolvería 1 adjunto presente");
        assert_eq!(report.media_missing.len(), 1, "1 adjunto ausente reportado");
        assert_eq!(count(&fx.db, "media_files").await, 0, "no escribe en BD");
        let target_entries: Vec<_> = std::fs::read_dir(&fx.target).unwrap().collect();
        assert!(target_entries.is_empty(), "no copia ficheros");
    }

    #[tokio::test]
    async fn sin_media_dir_el_motivo_es_media_dir_no_proporcionado() {
        let fx = fx().await;
        let items = r#"<item><title>foto.png</title><link>https://wp.example/?attachment_id=201</link><wp:post_name>foto</wp:post_name><wp:status>inherit</wp:status><wp:post_type>attachment</wp:post_type><wp:post_id>201</wp:post_id><wp:post_date>2020-03-01 10:00:00</wp:post_date><wp:attachment_url>https://wp.example/wp-content/uploads/foto.png</wp:attachment_url></item>"#;
        let input = write_wxr(fx.dir.path(), items);
        let options = ImportOptions {
            input,
            media_dir: None,
            map: None,
            dry_run: false,
        };

        let report = run_import(&fx.db, &options, &fx.target)
            .await
            .expect("import sin media_dir no aborta");

        assert_eq!(report.media_missing.len(), 1);
        assert!(
            report.media_missing[0]
                .reason
                .contains("media_dir no proporcionado"),
            "motivo distintivo: {}",
            report.media_missing[0].reason
        );
    }

    #[test]
    fn mapa_invalido_usa_invalid_map() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("map.json");
        std::fs::write(&path, "{no-json").expect("mapa");
        let err = load_custom_map(Some(&path)).expect_err("mapa invalido debe fallar");
        assert!(
            matches!(
                err.downcast_ref::<crate::import::ImportError>(),
                Some(crate::import::ImportError::InvalidMap { .. })
            ),
            "debe ser InvalidMap, fue: {err:?}"
        );
    }

    #[tokio::test]
    async fn input_inexistente_falla_sin_escribir() {
        let fx = fx().await;
        let missing = fx.dir.path().join("no-existe.wxr");
        let options = opts(missing, &fx.uploads);

        let err = run_import(&fx.db, &options, &fx.target)
            .await
            .expect_err("entrada inexistente debe ser error");
        let msg = format!("{err:?}");
        assert!(
            msg.contains("no-existe.wxr"),
            "el error debe mencionar la ruta: {msg}"
        );
        assert_eq!(count(&fx.db, "posts").await, 0);
    }

    #[tokio::test]
    async fn reporte_con_conteos_y_omisiones() {
        let fx = fx().await;
        let options = opts(full_wxr_path(), &fx.uploads);

        let report = run_import(&fx.db, &options, &fx.target)
            .await
            .expect("importación");

        assert_eq!(report.items_imported, 2, "post + página");
        assert_eq!(report.items_already_imported, 0);
        assert_eq!(report.media_imported, 1);
        assert_eq!(
            report.terms_created, 2,
            "categoría noticias + etiqueta rust"
        );
        assert_eq!(report.redirects_created, 1);
        assert!(report.errors.is_empty(), "sin errores: {:?}", report.errors);
        // Omitidos: el post en papelera (wp:103, trash) y el adjunto (wp:201, inherit). La página wp:102 es publish -> se importa a pages.
        let skipped_ids: Vec<&str> = report
            .skipped
            .iter()
            .map(|s| s.external_id.as_str())
            .collect();
        assert_eq!(skipped_ids, vec!["wp:103", "wp:201"]);
        assert!(
            report.skipped.iter().all(|s| !s.reason.is_empty()),
            "cada omitido lleva motivo"
        );

        let text = format_report(&report);
        assert!(
            text.contains("Episodios/Páginas importados: 2"),
            "reporte:\n{text}"
        );
        assert!(text.contains("wp:103"), "reporte lista omitidos:\n{text}");
        assert!(text.contains("wp:201"), "reporte lista omitidos:\n{text}");
        assert!(text.contains("trash"), "reporte incluye el motivo:\n{text}");
        assert!(text.contains("media"), "reporte incluye el motivo:\n{text}");
    }

    #[tokio::test]
    async fn item_roto_no_aborta_el_resto() {
        let fx = fx().await;
        let items = format!(
            "{}{}{}",
            item_xml("301", "post", "valido-uno", "publish"),
            // Slug inválido (espacios): error aislado en el ítem wp:302.
            item_xml("302", "post", "slug invalido", "publish"),
            item_xml("303", "post", "valido-dos", "publish"),
        );
        let input = write_wxr(fx.dir.path(), &items);
        let options = ImportOptions {
            input,
            media_dir: None,
            map: None,
            dry_run: false,
        };

        let report = run_import(&fx.db, &options, &fx.target)
            .await
            .expect("un ítem roto no aborta la importación");

        assert_eq!(report.items_imported, 2, "los válidos se importan");
        assert_eq!(report.errors.len(), 1, "un único error de ítem");
        assert_eq!(report.errors[0].external_id, "wp:302");
        assert_eq!(count(&fx.db, "episodes").await, 2);
    }

    #[tokio::test]
    async fn mapa_de_tipos_personalizado() {
        let fx = fx().await;
        let input = write_wxr(
            fx.dir.path(),
            &item_xml("401", "portfolio", "mi-portafolio", "publish"),
        );
        let map_path = fx.dir.path().join("map.json");
        std::fs::write(&map_path, r#"{"portfolio": "page"}"#).expect("mapa");
        let options = ImportOptions {
            input,
            media_dir: None,
            map: Some(map_path),
            dry_run: false,
        };

        let report = run_import(&fx.db, &options, &fx.target)
            .await
            .expect("importación con mapa");
        assert_eq!(report.items_imported, 1);

        let row = sqlx::query("SELECT slug FROM pages WHERE slug = 'mi-portafolio'")
            .fetch_one(&fx.db.read_pool)
            .await
            .expect("página importada");
        assert_eq!(row.get::<String, _>("slug"), "mi-portafolio");
    }

    #[tokio::test]
    async fn import_desde_directorio() {
        let fx = fx().await;
        let dir = fx.dir.path().join("entrada");
        std::fs::create_dir_all(&dir).expect("dir entrada");
        std::fs::copy(full_wxr_path(), dir.join("full.wxr")).expect("copia fixture");
        let options = opts(dir, &fx.uploads);

        let report = run_import(&fx.db, &options, &fx.target)
            .await
            .expect("importación desde directorio");
        assert_eq!(report.items_imported, 2);
    }

    #[tokio::test]
    async fn contenido_no_convertible_no_aborta_el_resto() {
        let fx = fx().await;
        let items = vec![
            WxrItem {
                post_id: "701".to_string(),
                post_type: "post".to_string(),
                title: "Válido".to_string(),
                slug: "valido".to_string(),
                content_html_raw: "<p>Contenido válido.</p>".to_string(),
                status: "publish".to_string(),
                post_date: "2020-03-01 10:00:00".to_string(),
                link: "https://wp.example/valido/".to_string(),
                terms: Vec::new(),
                thumbnail_id: None,
                attachment_url: None,
                parent_id: None,
                menu_order: None,
                postmeta: Vec::new(),
                comments: Vec::new(),
            },
            WxrItem {
                post_id: "702".to_string(),
                post_type: "post".to_string(),
                title: "Roto".to_string(),
                slug: "roto".to_string(),
                content_html_raw: "CONTENIDO_NO_CONVERTIBLE".to_string(),
                status: "publish".to_string(),
                post_date: "2020-03-01 10:00:00".to_string(),
                link: "https://wp.example/roto/".to_string(),
                terms: Vec::new(),
                thumbnail_id: None,
                attachment_url: None,
                parent_id: None,
                menu_order: None,
                postmeta: Vec::new(),
                comments: Vec::new(),
            },
            WxrItem {
                post_id: "703".to_string(),
                post_type: "post".to_string(),
                title: "También válido".to_string(),
                slug: "tambien-valido".to_string(),
                content_html_raw: "<p>Otro contenido válido.</p>".to_string(),
                status: "publish".to_string(),
                post_date: "2020-03-01 10:00:00".to_string(),
                link: "https://wp.example/tambien-valido/".to_string(),
                terms: Vec::new(),
                thumbnail_id: None,
                attachment_url: None,
                parent_id: None,
                menu_order: None,
                postmeta: Vec::new(),
                comments: Vec::new(),
            },
        ];

        let report = import_items_impl(&fx.db, items, &HashMap::new(), None, false, |html| {
            if html == "CONTENIDO_NO_CONVERTIBLE" {
                return Err(crate::import::ImportError::Conversion(
                    "contenido no convertible".to_string(),
                ));
            }
            convert_wordpress_html(html)
        })
        .await
        .expect("un ítem no convertible no debe abortar el lote");

        assert_eq!(report.items_imported, 2, "los válidos se importan");
        assert_eq!(report.errors.len(), 1, "el roto se registra como error");
        assert_eq!(report.errors[0].external_id, "wp:702");
        assert!(
            report.errors[0].reason.contains("no convertible"),
            "motivo: {}",
            report.errors[0].reason
        );
        assert_eq!(count(&fx.db, "episodes").await, 2);
    }

    #[tokio::test]
    async fn contenido_no_convertible_no_aborta_el_resto_2() {
        let fx = fx().await;
        let items = vec![
            WxrItem {
                post_id: "701".to_string(),
                post_type: "post".to_string(),
                title: "Válido".to_string(),
                slug: "valido".to_string(),
                content_html_raw: "<p>Contenido válido.</p>".to_string(),
                status: "publish".to_string(),
                post_date: "2020-03-01 10:00:00".to_string(),
                link: "https://wp.example/valido/".to_string(),
                terms: Vec::new(),
                thumbnail_id: None,
                attachment_url: None,
                parent_id: None,
                menu_order: None,
                postmeta: Vec::new(),
                comments: Vec::new(),
            },
            WxrItem {
                post_id: "702".to_string(),
                post_type: "post".to_string(),
                title: "Roto".to_string(),
                slug: "roto".to_string(),
                content_html_raw: "CONTENIDO_NO_CONVERTIBLE".to_string(),
                status: "publish".to_string(),
                post_date: "2020-03-01 10:00:00".to_string(),
                link: "https://wp.example/roto/".to_string(),
                terms: Vec::new(),
                thumbnail_id: None,
                attachment_url: None,
                parent_id: None,
                menu_order: None,
                postmeta: Vec::new(),
                comments: Vec::new(),
            },
            WxrItem {
                post_id: "703".to_string(),
                post_type: "post".to_string(),
                title: "También válido".to_string(),
                slug: "tambien-valido".to_string(),
                content_html_raw: "<p>Otro contenido válido.</p>".to_string(),
                status: "publish".to_string(),
                post_date: "2020-03-01 10:00:00".to_string(),
                link: "https://wp.example/tambien-valido/".to_string(),
                terms: Vec::new(),
                thumbnail_id: None,
                attachment_url: None,
                parent_id: None,
                menu_order: None,
                postmeta: Vec::new(),
                comments: Vec::new(),
            },
        ];

        let report = import_items_impl(&fx.db, items, &HashMap::new(), None, false, |html| {
            if html == "CONTENIDO_NO_CONVERTIBLE" {
                return Err(crate::import::ImportError::Conversion(
                    "contenido no convertible".to_string(),
                ));
            }
            convert_wordpress_html(html)
        })
        .await
        .expect("un ítem no convertible no debe abortar el lote");

        assert_eq!(report.items_imported, 2, "los válidos se importan");
        assert_eq!(report.errors.len(), 1, "el roto se registra como error");
        assert_eq!(report.errors[0].external_id, "wp:702");
        assert!(
            report.errors[0].reason.contains("no convertible"),
            "motivo: {}",
            report.errors[0].reason
        );
        assert_eq!(count(&fx.db, "episodes").await, 2);
    }

    #[tokio::test]
    async fn end_to_end_fixture_completo() {
        let fx = fx().await;
        let options = opts(full_wxr_path(), &fx.uploads);

        let report = run_import(&fx.db, &options, &fx.target)
            .await
            .expect("importación e2e");
        assert_eq!(report.items_imported, 2);

        // (a) Los episodes existen con sus slugs y la serie blog; la página
        // existe en pages. La imagen destacada quedó resuelta.
        let eps_rows = sqlx::query(
            "SELECT e.slug AS slug, e.status AS status, s.slug AS series_slug \
             FROM episodes e JOIN series s ON s.id = e.series_id \
             WHERE s.slug = 'blog' ORDER BY e.slug",
        )
        .fetch_all(&fx.db.read_pool)
        .await
        .expect("episodes");
        assert_eq!(eps_rows.len(), 1);
        let primer = &eps_rows[0];
        assert_eq!(primer.get::<String, _>("slug"), "mi-primer-post");
        assert_eq!(primer.get::<String, _>("status"), "published");

        let pages_rows = sqlx::query("SELECT slug FROM pages ORDER BY slug")
            .fetch_all(&fx.db.read_pool)
            .await
            .expect("pages");
        assert_eq!(pages_rows.len(), 1);
        assert_eq!(pages_rows[0].get::<String, _>("slug"), "sobre-mi");

        // Términos asociados al episode (category + tag).
        let assoc = sqlx::query(
            "SELECT t.taxonomy AS tax FROM episode_terms et \
             JOIN terms t ON t.id = et.term_id \
             JOIN episodes e ON e.id = et.episode_id \
             WHERE e.slug = 'mi-primer-post' ORDER BY t.taxonomy",
        )
        .fetch_all(&fx.db.read_pool)
        .await
        .expect("términos");
        let taxes: Vec<String> = assoc.iter().map(|r| r.get::<String, _>("tax")).collect();
        assert_eq!(taxes, vec!["category", "tag"]);

        // (b) Redirecciones 301 donde el permalink WP difiere de la ruta
        // canónica de skribo. La página `/sobre-mi/` no genera redirect porque
        // su permalink WP ya coincide con la ruta canónica (from == to).
        let redirs =
            sqlx::query("SELECT from_path, to_path, status_code FROM redirects ORDER BY from_path")
                .fetch_all(&fx.db.read_pool)
                .await
                .expect("redirects");
        assert_eq!(
            redirs.len(),
            1,
            "solo el post genera redirect (page coincide)"
        );
        assert_eq!(
            redirs[0].get::<String, _>("from_path"),
            "/2020/03/mi-primer-post/"
        );
        assert_eq!(
            redirs[0].get::<String, _>("to_path"),
            "/blog/mi-primer-post/"
        );
        assert_eq!(redirs[0].get::<i64, _>("status_code"), 301);

        // (c) El contenido importado es localizable por búsqueda FTS5.
        let hits = sqlx::query(
            "SELECT e.slug AS slug FROM episodes_fts \
             JOIN episodes e ON e.id = episodes_fts.rowid \
             WHERE episodes_fts MATCH 'termometrocuantico'",
        )
        .fetch_all(&fx.db.read_pool)
        .await
        .expect("búsqueda FTS5");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].get::<String, _>("slug"), "mi-primer-post");

        // Reejecución idempotente: no duplica episodes ni medios.
        let again = run_import(&fx.db, &options, &fx.target)
            .await
            .expect("segunda importación");
        assert_eq!(again.items_imported, 0);
        assert_eq!(again.items_already_imported, 2);
        assert_eq!(count(&fx.db, "episodes").await, 1);
        assert_eq!(count(&fx.db, "pages").await, 1);
        assert_eq!(count(&fx.db, "media_files").await, 1);
    }
}
