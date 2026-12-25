//! Parser WXR (WordPress eXtended RSS) por streaming y mapeo de tipos/estados.

use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::models::meta::AudioMeta;
use crate::models::meta::EpisodeMeta;
use crate::models::meta::VideoMeta;
use crate::models::meta::VideoPlatform;
use crate::models::EpisodeStatus;
use crate::models::SeriesType;

use super::{ImportError, WxrComment, WxrItem, WxrTerm};

/// Resultado del mapeo de estado de WordPress al Modelo B.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappedStatus {
    /// Publicado en skribo.
    Published,
    /// Borrador en skribo.
    Draft,
    /// Programado para publicación.
    Scheduled,
    /// El ítem debe omitirse (trash/auto-draft/inherit).
    Skip,
}

/// Mapea un `wp:status` de WordPress al estado/disposición de importación.
///
/// Modelo B:
/// - `publish` → `Published`
/// - `draft` / `pending` → `Draft`
/// - `future` / `private` → `Scheduled`
/// - `trash` / `auto-draft` / `inherit` → `Skip`
/// - Cualquier otro estado desconocido → `Draft` (conservador).
pub fn map_status(wp_status: &str) -> MappedStatus {
    match wp_status.trim().to_lowercase().as_str() {
        "publish" => MappedStatus::Published,
        "draft" | "pending" => MappedStatus::Draft,
        "future" | "private" => MappedStatus::Scheduled,
        "trash" | "auto-draft" | "inherit" => MappedStatus::Skip,
        _ => MappedStatus::Draft,
    }
}

/// Convierte un [`MappedStatus`] al [`EpisodeStatus`] de skribo.
///
/// Devuelve `None` cuando el ítem debe omitirse (`Skip`).
pub fn mapped_status_to_episode_status(status: MappedStatus) -> Option<EpisodeStatus> {
    match status {
        MappedStatus::Published => Some(EpisodeStatus::Published),
        MappedStatus::Draft => Some(EpisodeStatus::Draft),
        MappedStatus::Scheduled => Some(EpisodeStatus::Scheduled),
        MappedStatus::Skip => None,
    }
}

/// Extrae la URL y embed_id de YouTube desde contenido o meta explícito.
///
/// Soporta `youtube.com/watch?v=ID`, `youtu.be/ID` y `youtube.com/embed/ID`.
/// El meta explícito `youtube_url` prevalece a la URL embebida en contenido.
pub fn extract_youtube_video(
    explicit_youtube_url: Option<&str>,
    content: &str,
) -> Option<VideoMeta> {
    // El meta explícito tiene prioridad.
    if let Some(url) = explicit_youtube_url {
        let trimmed = url.trim();
        if !trimmed.is_empty() {
            if let Some(id) = extract_yt_id(trimmed) {
                return Some(VideoMeta {
                    url: trimmed.to_string(),
                    platform: VideoPlatform::Youtube,
                    embed_id: Some(id),
                    duration: None,
                });
            }
        }
    }
    // Extracción desde el contenido HTML.
    extract_yt_from_content(content)
}

/// Intenta extraer la ID del vídeo de una URL de YouTube.
///
/// Soporta: `youtube.com/watch?v=ID`, `youtu.be/ID`, `youtube.com/embed/ID`.
fn extract_yt_id(url: &str) -> Option<String> {
    let url_lower = url.to_lowercase();

    // youtube.com/watch?v=ID
    if let Some(idx) = url_lower.find("v=") {
        let start = idx + 2;
        let rest = &url[start.min(url.len())..];
        let end = rest
            .find(['&', '?', '#', '"', ' ', '/'])
            .unwrap_or(rest.len());
        let id = &rest[..end];
        let id_trimmed = id.trim();
        if !id_trimmed.is_empty() {
            return Some(id_trimmed.to_string());
        }
    }

    // youtu.be/ID
    if let Some(idx) = url_lower.find("youtu.be/") {
        let start = idx + 9;
        let rest = &url[start.min(url.len())..];
        let end = rest
            .find(['&', '?', '#', '"', ' ', '/'])
            .unwrap_or(rest.len());
        let id = &rest[..end];
        let id_trimmed = id.trim();
        if !id_trimmed.is_empty() {
            return Some(id_trimmed.to_string());
        }
    }

    // youtube.com/embed/ID
    if let Some(idx) = url_lower.find("youtube.com/embed/") {
        let start = idx + 18;
        let rest = &url[start.min(url.len())..];
        let end = rest
            .find(['&', '?', '#', '"', ' ', '/'])
            .unwrap_or(rest.len());
        let id = &rest[..end];
        let id_trimmed = id.trim();
        if !id_trimmed.is_empty() {
            return Some(id_trimmed.to_string());
        }
    }

    None
}

/// Extrae la primera URL de YouTube desde un contenido HTML.
///
/// Busca URLs de YouTube en atributos `href=` y `src=` de `<a>` e `<iframe>`.
fn extract_yt_from_content(content: &str) -> Option<VideoMeta> {
    // Patrón simple: buscamos cualquier URL que contenga youtube.com o youtu.be.
    let mut search_from = 0;
    while search_from < content.len() {
        // Buscamos "youtube.com" o "youtu.be" en el resto.
        let yt_idx = find_substring(content, search_from, "youtube.com")
            .or_else(|| find_substring(content, search_from, "youtu.be"));
        let Some(yt_pos) = yt_idx else { break };

        // Retrobamos hacia atrás para localizar el inicio de la URL (https:// o //).
        let has_https = yt_pos >= 8 && content[yt_pos - 8..yt_pos] == *"https://";
        let has_protocol_rel = !has_https && yt_pos >= 2 && content[yt_pos - 2..yt_pos] == *"//";
        let url_start = if has_https {
            yt_pos - 8
        } else if has_protocol_rel {
            yt_pos - 2
        } else {
            yt_pos
        };

        // Avançamos hacia adelante para localizar el fin de la URL.
        let rest = &content[url_start.min(content.len())..];
        let url_end_rel = rest.find(['"', ' ', '\'', '>']).unwrap_or(rest.len());
        let url = rest[..url_end_rel].trim().to_string();

        if let Some(id) = extract_yt_id(&url) {
            return Some(VideoMeta {
                url,
                platform: VideoPlatform::Youtube,
                embed_id: Some(id),
                duration: None,
            });
        }
        search_from = url_start + 1;
    }
    None
}

/// Busca un substring en una string desde una posición inicial.
fn find_substring(haystack: &str, from: usize, needle: &str) -> Option<usize> {
    let from = from.min(haystack.len());
    haystack[from..].find(needle).map(|i| from + i)
}

/// Construye el `EpisodeMeta` para un CPT `podcast` desde sus metas WXR.
///
/// Consume `number`, `season`, `mp3-url`, `duration`, `anchor-guid`,
/// `_atareao_podcast_audio_length`, `youtube_url`, `transcript-srt`.
pub fn map_podcast_episode_meta(item: &WxrItem) -> EpisodeMeta {
    let mut meta = EpisodeMeta::default();

    // mp3-url: decodificar doble URL-encoding (Anchor).
    if let Some(raw) = item.meta("mp3-url") {
        let url = decode_double_url_encoding(raw.trim());
        if !url.is_empty() {
            meta.audio = Some(AudioMeta {
                url,
                duration: None,
                guid: None,
                size_bytes: None,
                mime: Some("audio/mpeg".to_string()),
            });
        }
    }

    // duration HH:MM:SS → segundos.
    if let Some(dur) = item.meta("duration") {
        if let Some(secs) = parse_duration_hms(dur.trim()) {
            if let Some(audio) = meta.audio.as_mut() {
                audio.duration = Some(secs);
            }
        }
    }

    // anchor-guid.
    if let Some(guid) = item.meta("anchor-guid") {
        let trimmed = guid.trim();
        if !trimmed.is_empty() {
            if let Some(audio) = meta.audio.as_mut() {
                audio.guid = Some(trimmed.to_string());
            }
        }
    }

    // _atareao_podcast_audio_length: PHP serializado → campo `bytes`.
    if let Some(raw) = item.meta("_atareao_podcast_audio_length") {
        if let Some(bytes) = parse_php_serialized_bytes(raw.trim()) {
            if let Some(audio) = meta.audio.as_mut() {
                audio.size_bytes = Some(bytes);
            }
        }
    }

    // youtube_url → video.
    if let Some(yt_url) = item.meta("youtube_url") {
        let trimmed = yt_url.trim();
        if !trimmed.is_empty() {
            if let Some(id) = extract_yt_id(trimmed) {
                meta.video = Some(VideoMeta {
                    url: trimmed.to_string(),
                    platform: VideoPlatform::Youtube,
                    embed_id: Some(id),
                    duration: None,
                });
            }
        }
    }

    // transcript-srt → custom.transcript_srt.
    if let Some(srt) = item.meta("transcript-srt") {
        let trimmed = srt.trim();
        if !trimmed.is_empty() {
            if meta.custom.is_null() || !meta.custom.is_object() {
                meta.custom = serde_json::json!({});
            }
            if let Some(obj) = meta.custom.as_object() {
                // Clonamos e insertamos (serde_json::Map no permite insertar
                // una clave nueva a través del IndexMut; hay que usar insert).
                let mut new_custom = obj.clone();
                new_custom.insert(
                    "transcript_srt".to_string(),
                    serde_json::Value::String(trimmed.to_string()),
                );
                meta.custom = serde_json::Value::Object(new_custom);
            }
        }
    }

    // Si no hay audio pero hay youtube_url, creamos un audio mínimo con mime.
    if meta.audio.is_none() && meta.video.is_some() {
        meta.audio = Some(AudioMeta {
            url: String::new(),
            duration: None,
            guid: None,
            size_bytes: None,
            mime: Some("audio/mpeg".to_string()),
        });
    }

    meta
}

/// Decodifica doble URL-encoding de forma segura (iterativo, máx iteraciones).
///
/// Ejemplo: `%252F` → se decodifica `25` → `%` y después `2F` → `/` →
/// el resultado es `/`. Se decodifica iterativamente hasta estabilizar.
fn decode_double_url_encoding(input: &str) -> String {
    let mut current = input.to_string();
    for _ in 0..5 {
        let decoded = percent_decode(&current);
        if decoded == current {
            break;
        }
        current = decoded;
    }
    current
}

/// Decodifica percent-encoding (`%XX` → bytes) de forma segura.
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut result = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = &bytes[i + 1..i + 3];
            if let Some(byte) = decode_hex_pair(hex) {
                result.push(byte);
                i += 3;
                continue;
            }
        }
        result.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(result).unwrap_or_else(|_| input.to_string())
}

/// Decodifica un par de bytes hex (`[A-Fa-f0-9]{2}`) a un byte.
fn decode_hex_pair(pair: &[u8]) -> Option<u8> {
    if pair.len() != 2 {
        return None;
    }
    let hi = nibble(pair[0]);
    let lo = nibble(pair[1]);
    match (hi, lo) {
        (Some(h), Some(l)) => Some((h << 4) | l),
        _ => None,
    }
}

fn nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parsea un duración `HH:MM:SS` a segundos.
fn parse_duration_hms(s: &str) -> Option<i32> {
    let parts: Vec<&str> = s.split(':').collect();
    if parts.len() != 3 {
        return None;
    }
    let h = parts[0].trim().parse::<i32>().ok();
    let m = parts[1].trim().parse::<i32>().ok();
    let sec = parts[2].trim().parse::<i32>().ok();
    match (h, m, sec) {
        (Some(hh), Some(mm), Some(ss)) if hh >= 0 && mm >= 0 && ss >= 0 => {
            Some(hh * 3600 + mm * 60 + ss)
        }
        _ => None,
    }
}

/// Extrae el campo `bytes` de un PHP serializado `a:1:{s:5:"bytes";i:12345;}`.
fn parse_php_serialized_bytes(s: &str) -> Option<i64> {
    // Patrón: i:NUMERO;
    let mut search = s;
    while let Some(idx) = search.find("i:") {
        let rest = &search[idx + 2..];
        let end = rest.find(';').unwrap_or(rest.len());
        let num_str = rest[..end].trim();
        if let Ok(n) = num_str.parse::<i64>() {
            return Some(n);
        }
        search = rest;
    }
    None
}

/// Construye el `EpisodeMeta` para ítems tipo `software`/`aplicaciones` y
/// tutoriales/capítulos con vídeo embebido.
///
/// Extrae la URL de YouTube desde `content:encoded` con prioridad para el
/// meta `youtube_url` explícito.
pub fn map_show_episode_meta(item: &WxrItem) -> EpisodeMeta {
    let mut meta = EpisodeMeta::default();
    let explicit = item.meta("youtube_url");
    if let Some(video) = extract_youtube_video(explicit.as_deref(), &item.content_html_raw) {
        meta.video = Some(video);
    }
    meta
}

/// Serie destino para un ítem WXR según la tabla de mapeo Modelo B.
///
/// Devuelve `None` para `page` y `attachment` (van `pages`/`media_files`), y
/// `Some((slug, SeriesType, title))` para el resto. El tutorial CPT produce una
/// serie por tutorial con su slug.
pub fn series_for_item(item: &WxrItem) -> Option<(String, SeriesType, String)> {
    let post_type = item.post_type.trim().to_lowercase();
    match post_type.as_str() {
        "post" => Some(("blog".to_string(), SeriesType::Post, "Blog".to_string())),
        "podcast" => Some((
            "podcast".to_string(),
            SeriesType::Podcast,
            "Podcast".to_string(),
        )),
        "tutorial" => Some((
            item.slug.trim().to_lowercase(),
            SeriesType::Show,
            item.title.clone(),
        )),
        "chapter" | "capitulo" => {
            // Los capítulos pertenecen a la serie del tutorial padre; el slug
            // de la serie lo resuelve posteriormente (por parent_id). Aquí
            // devuelve None porque no podemos saber el tutorial slug sin el
            // contexto del lote.
            None
        }
        "software" => Some((
            "software".to_string(),
            SeriesType::Show,
            "Software".to_string(),
        )),
        "aplicacion" | "aplicaciones" => Some((
            "aplicaciones".to_string(),
            SeriesType::Show,
            "Aplicaciones".to_string(),
        )),
        "page" | "attachment" => None,
        _ => {
            // CPT desconocido: serie con slug = wp:post_type, type Post.
            let slug = item.post_type.trim().to_lowercase();
            if slug.is_empty() {
                None
            } else {
                Some((slug, SeriesType::Post, item.title.clone()))
            }
        }
    }
}

/// Parsea un fichero WXR y devuelve los ítems encontrados (en order).
///
/// Parser por streaming: recorre `<item>` sin cargar el DOM completo.
/// Tolera namespaces (`wp:`, `content:`, `dc:`) y campos ausentes.
pub fn parse_wxr_file(path: &Path) -> Result<Vec<WxrItem>, ImportError> {
    let file = File::open(path).map_err(|source| ImportError::ReadInput {
        path: path.to_path_buf(),
        source,
    })?;
    let reader = BufReader::new(file);
    parse_wxr_reader(reader)
}

/// Parsea un WXR desde un slice de bytes.
pub fn parse_wxr_bytes(xml: &[u8]) -> Result<Vec<WxrItem>, ImportError> {
    parse_wxr_reader(std::io::Cursor::new(xml))
}

/// Parsea un WXR desde cualquier `BufRead`.
pub fn parse_wxr_reader<R: std::io::BufRead>(reader: R) -> Result<Vec<WxrItem>, ImportError> {
    let mut xml = Reader::from_reader(reader);
    // No activamos trim_text global para no alterar contenido (p. ej. content:encoded).
    let mut buf = Vec::new();
    let mut items = Vec::new();

    let mut current: Option<WxrItemBuilder> = None;
    // Campo de texto simple que estamos capturando dentro de un <item>.
    let mut current_field: Option<Field> = None;
    let mut field_text = String::new();
    // Estado para <wp:postmeta>.
    let mut in_postmeta = false;
    let mut meta_key: Option<String> = None;
    let mut meta_value: Option<String> = None;
    // Para capturar texto dentro de meta_key/meta_value.
    let mut in_meta_key = false;
    let mut in_meta_value = false;
    let mut meta_text = String::new();
    // Estado para <wp:comment>.
    let mut in_comment = false;
    let mut current_comment: Option<WxrCommentBuilder> = None;

    loop {
        match xml.read_event_into(&mut buf)? {
            Event::Start(ref e) => {
                let name = e.name();
                let name_ref = name.as_ref();
                if name_ref == b"item" && current.is_none() {
                    current = Some(WxrItemBuilder::default());
                } else if current.is_some() {
                    if in_comment {
                        if let Some(cb) = current_comment.as_mut() {
                            match name_ref {
                                b"wp:comment_id" => cb.id = cb.collect(&mut field_text),
                                b"wp:comment_post_id" => cb.post_id = cb.collect(&mut field_text),
                                b"wp:comment_author" => {
                                    cb.author_name = cb.collect(&mut field_text)
                                }
                                b"wp:comment_author_email" => {
                                    cb.author_email = cb.collect_opt(&mut field_text)
                                }
                                b"wp:comment_author_url" => {
                                    cb.author_url = cb.collect_opt(&mut field_text)
                                }
                                b"wp:comment_content" => cb.content = cb.collect(&mut field_text),
                                b"wp:comment_parent" => cb.parent = cb.collect_opt(&mut field_text),
                                b"wp:comment_approved" => cb.approved = cb.collect(&mut field_text),
                                b"wp:comment_date" => cb.date = cb.collect(&mut field_text),
                                _ => {}
                            }
                        }
                    } else if in_postmeta {
                        match name_ref {
                            b"wp:meta_key" => {
                                in_meta_key = true;
                                meta_text.clear();
                            }
                            b"wp:meta_value" => {
                                in_meta_value = true;
                                meta_text.clear();
                            }
                            _ => {}
                        }
                    } else {
                        match name_ref {
                            b"wp:comment" => {
                                in_comment = true;
                                current_comment = Some(WxrCommentBuilder::default());
                                field_text.clear();
                            }
                            b"wp:postmeta" => {
                                in_postmeta = true;
                                meta_key = None;
                                meta_value = None;
                            }
                            b"category" => {
                                // Capturamos atributos y el texto del elemento.
                                let (taxonomy, slug) = category_attrs(e);
                                current_field = Some(Field::Category { taxonomy, slug });
                                field_text.clear();
                            }
                            b"title" => {
                                start_field(&mut current_field, &mut field_text, Field::Title)
                            }
                            b"link" => {
                                start_field(&mut current_field, &mut field_text, Field::Link)
                            }
                            b"wp:post_id" => {
                                start_field(&mut current_field, &mut field_text, Field::PostId)
                            }
                            b"wp:post_type" => {
                                start_field(&mut current_field, &mut field_text, Field::PostType)
                            }
                            b"wp:post_name" => {
                                start_field(&mut current_field, &mut field_text, Field::Slug)
                            }
                            b"wp:status" => {
                                start_field(&mut current_field, &mut field_text, Field::Status)
                            }
                            b"wp:post_date" => {
                                start_field(&mut current_field, &mut field_text, Field::PostDate)
                            }
                            b"content:encoded" => start_field(
                                &mut current_field,
                                &mut field_text,
                                Field::ContentEncoded,
                            ),
                            b"wp:attachment_url" => start_field(
                                &mut current_field,
                                &mut field_text,
                                Field::AttachmentUrl,
                            ),
                            b"wp:post_parent" => {
                                start_field(&mut current_field, &mut field_text, Field::ParentId)
                            }
                            b"wp:menu_order" => {
                                start_field(&mut current_field, &mut field_text, Field::MenuOrder)
                            }
                            _ => {
                                // Campo no relevante: lo ignoramos (pero no tocamos current_field
                                // si ya estamos capturando otro, cosa que no ocurre aquí).
                            }
                        }
                    }
                }
            }
            Event::Empty(ref e) => {
                // Elementos vacíos tipo <wp:post_name/> o <category .../>
                let name = e.name();
                let name_ref = name.as_ref();
                if let Some(item) = current.as_mut() {
                    if !in_postmeta && name_ref == b"category" {
                        let (taxonomy, slug) = category_attrs(e);
                        // Sin texto: nombre vacío.
                        push_term(item, taxonomy, slug, String::new());
                    }
                    // Otros empty no aportan texto; los ignoramos.
                }
            }
            Event::Text(ref e) => {
                let text = e.unescape().map_err(ImportError::Xml)?;
                if in_comment {
                    field_text.push_str(&text);
                } else if in_meta_key || in_meta_value {
                    meta_text.push_str(&text);
                } else if current_field.is_some() {
                    field_text.push_str(&text);
                }
            }
            Event::CData(ref e) => {
                // En quick-xml 0.36 el decode de BytesCData es crate-private;
                // el contenido CDATA no tiene escapes XML, así que UTF-8 directo es seguro.
                let text = String::from_utf8_lossy(e.as_ref()).into_owned();
                if in_comment {
                    field_text.push_str(&text);
                } else if in_meta_key || in_meta_value {
                    meta_text.push_str(&text);
                } else if current_field.is_some() {
                    field_text.push_str(&text);
                }
            }
            Event::End(ref e) => {
                let name = e.name();
                let name_ref = name.as_ref();
                if name_ref == b"item" {
                    if let Some(builder) = current.take() {
                        items.push(builder.build());
                    }
                    current_field = None;
                    field_text.clear();
                    in_postmeta = false;
                    in_meta_key = false;
                    in_meta_value = false;
                    in_comment = false;
                    current_comment = None;
                } else if let Some(item) = current.as_mut() {
                    if in_comment {
                        if name_ref == b"wp:comment" {
                            if let Some(cb) = current_comment.take() {
                                if cb.approved.trim() != "post-trashed" {
                                    item.comments.push(cb.build());
                                }
                            }
                            in_comment = false;
                            field_text.clear();
                        } else if let Some(cb) = current_comment.as_mut() {
                            match name_ref {
                                b"wp:comment_id" => cb.id = cb.take(&mut field_text),
                                b"wp:comment_post_id" => cb.post_id = cb.take(&mut field_text),
                                b"wp:comment_author" => cb.author_name = cb.take(&mut field_text),
                                b"wp:comment_author_email" => {
                                    cb.author_email = cb.take_opt(&mut field_text)
                                }
                                b"wp:comment_author_url" => {
                                    cb.author_url = cb.take_opt(&mut field_text)
                                }
                                b"wp:comment_content" => cb.content = cb.take(&mut field_text),
                                b"wp:comment_parent" => cb.parent = cb.take_opt(&mut field_text),
                                b"wp:comment_approved" => cb.approved = cb.take(&mut field_text),
                                b"wp:comment_date" => cb.date = cb.take(&mut field_text),
                                _ => {}
                            }
                        }
                    } else if in_postmeta {
                        match name_ref {
                            b"wp:meta_key" => {
                                in_meta_key = false;
                                meta_key = Some(meta_text.clone());
                                meta_text.clear();
                            }
                            b"wp:meta_value" => {
                                in_meta_value = false;
                                meta_value = Some(meta_text.clone());
                                meta_text.clear();
                            }
                            b"wp:postmeta" => {
                                if let (Some(k), Some(v)) = (meta_key.take(), meta_value.take()) {
                                    let key = k.trim().to_string();
                                    let value = v.trim().to_string();
                                    if key == "_thumbnail_id" && !value.is_empty() {
                                        item.thumbnail_id = Some(value.clone());
                                    }
                                    if !key.is_empty() {
                                        item.postmeta.push(super::WxrMeta { key, value });
                                    }
                                }
                                in_postmeta = false;
                                in_meta_key = false;
                                in_meta_value = false;
                                meta_text.clear();
                            }
                            _ => {}
                        }
                    } else if let Some(field) = current_field.take() {
                        // Solo consumimos el fin si coincide con el campo que capturamos.
                        if field_matches_end(&field, name_ref) {
                            apply_field(item, field, std::mem::take(&mut field_text));
                        } else {
                            // No era nuestro fin (raro); restauramos.
                            // Esto no debería ocurrir con XML bien formado.
                            current_field = Some(field);
                        }
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }

    Ok(items)
}

/// Campo simple que estamos capturando dentro de un `<item>`.
#[derive(Debug)]
enum Field {
    Title,
    Link,
    PostId,
    PostType,
    Slug,
    Status,
    PostDate,
    ContentEncoded,
    AttachmentUrl,
    ParentId,
    MenuOrder,
    Category { taxonomy: String, slug: String },
}

fn start_field(current: &mut Option<Field>, text: &mut String, field: Field) {
    *current = Some(field);
    text.clear();
}

fn field_matches_end(field: &Field, name: &[u8]) -> bool {
    matches!(
        (field, name),
        (Field::Title, b"title")
            | (Field::Link, b"link")
            | (Field::PostId, b"wp:post_id")
            | (Field::PostType, b"wp:post_type")
            | (Field::Slug, b"wp:post_name")
            | (Field::Status, b"wp:status")
            | (Field::PostDate, b"wp:post_date")
            | (Field::ContentEncoded, b"content:encoded")
            | (Field::AttachmentUrl, b"wp:attachment_url")
            | (Field::ParentId, b"wp:post_parent")
            | (Field::MenuOrder, b"wp:menu_order")
            | (Field::Category { .. }, b"category")
    )
}

fn apply_field(item: &mut WxrItemBuilder, field: Field, value: String) {
    match field {
        Field::Title => item.title = value,
        Field::Link => item.link = value.trim().to_string(),
        Field::PostId => item.post_id = value.trim().to_string(),
        Field::PostType => item.post_type = value.trim().to_string(),
        Field::Slug => item.slug = value.trim().to_string(),
        Field::Status => item.status = value.trim().to_string(),
        Field::PostDate => item.post_date = value.trim().to_string(),
        Field::ContentEncoded => item.content_html_raw = value,
        Field::AttachmentUrl => {
            let v = value.trim().to_string();
            if !v.is_empty() {
                item.attachment_url = Some(v);
            }
        }
        Field::ParentId => {
            let v = value.trim().to_string();
            if !v.is_empty() {
                item.parent_id = Some(v);
            }
        }
        Field::MenuOrder => {
            let v = value.trim().to_string();
            if !v.is_empty() {
                item.menu_order = Some(v);
            }
        }
        Field::Category { taxonomy, slug } => {
            push_term(item, taxonomy, slug, value);
        }
    }
}

fn push_term(item: &mut WxrItemBuilder, taxonomy: String, slug: String, name: String) {
    // Solo conservamos taxonomías conocidas/relevantes? El spec dice
    // "términos de WordPress" y el mapeo category/post_tag lo hace la capa 7.
    // Aquí guardamos todos los términos del item; la capa de persistencia decidirá.
    // Si no hay taxonomía (raro), lo ignoramos.
    if taxonomy.is_empty() {
        return;
    }
    item.terms.push(WxrTerm {
        taxonomy,
        slug,
        name: name.trim().to_string(),
    });
}

fn category_attrs(e: &BytesStart<'_>) -> (String, String) {
    let mut taxonomy = String::new();
    let mut slug = String::new();
    for attr in e.attributes().flatten() {
        let key = attr.key.as_ref();
        let value = attr
            .unescape_value()
            .unwrap_or_else(|_| String::from_utf8_lossy(&attr.value).into_owned().into());
        let value = value.into_owned();
        match key {
            b"domain" => taxonomy = value,
            b"nicename" => slug = value,
            _ => {}
        }
    }
    (taxonomy, slug)
}

#[derive(Debug, Default)]
struct WxrItemBuilder {
    post_id: String,
    post_type: String,
    title: String,
    slug: String,
    content_html_raw: String,
    status: String,
    post_date: String,
    link: String,
    parent_id: Option<String>,
    menu_order: Option<String>,
    postmeta: Vec<super::WxrMeta>,
    terms: Vec<WxrTerm>,
    thumbnail_id: Option<String>,
    attachment_url: Option<String>,
    comments: Vec<WxrComment>,
}

impl WxrItemBuilder {
    fn build(self) -> WxrItem {
        // El fix: para los comments que no tienen un wp:comment_post_id explícito,
        // se asigna el post_id del ítem (estándar WXR de WordPress no emite
        // wp:comment_post_id; los comments son anidados dentro de su <item>).
        let comments_with_inherited_post_id = self
            .comments
            .into_iter()
            .map(|c| {
                if c.post_id.trim().is_empty() {
                    // El comment no tiene un post_id: le asignamos el del ítem.
                    WxrComment {
                        comment_id: c.comment_id,
                        post_id: self.post_id.clone(),
                        author_name: c.author_name,
                        author_email: c.author_email,
                        author_url: c.author_url,
                        content: c.content,
                        parent_id: c.parent_id,
                        status: c.status,
                        created_at: c.created_at,
                    }
                } else {
                    // El comment ya tiene un post_id explícito: lo preserva.
                    c
                }
            })
            .collect::<Vec<_>>();

        WxrItem {
            post_id: self.post_id,
            post_type: self.post_type,
            title: self.title,
            slug: self.slug,
            content_html_raw: self.content_html_raw,
            status: self.status,
            post_date: self.post_date,
            link: self.link,
            parent_id: self.parent_id,
            menu_order: self.menu_order,
            postmeta: self.postmeta,
            terms: self.terms,
            thumbnail_id: self.thumbnail_id,
            attachment_url: self.attachment_url,
            comments: comments_with_inherited_post_id,
        }
    }
}

/// Acumulador temporal de los campos de un `<wp:comment>` del WXR.
#[derive(Debug, Default)]
struct WxrCommentBuilder {
    id: String,
    post_id: String,
    author_name: String,
    author_email: Option<String>,
    author_url: Option<String>,
    content: String,
    parent: Option<String>,
    approved: String,
    date: String,
}

impl WxrCommentBuilder {
    /// Acaptura el texto actual y lo limpia, devolven como `String`.
    fn take(&mut self, text: &mut String) -> String {
        let v = std::mem::take(text).trim().to_string();
        v
    }

    /// Como `Option<String>`: `None` si vacío.
    fn take_opt(&mut self, text: &mut String) -> Option<String> {
        let v = self.take(text);
        if v.is_empty() {
            None
        } else {
            Some(v)
        }
    }

    /// Alias de [`take`] para el rama de `Start` (consistencia de nombres).
    fn collect(&mut self, text: &mut String) -> String {
        self.take(text)
    }

    /// Alias de [`take_opt`].
    fn collect_opt(&mut self, text: &mut String) -> Option<String> {
        self.take_opt(text)
    }

    fn build(self) -> WxrComment {
        // `wp:comment_parent=0` significa "sin padre" (no hilo): lo nullificamos.
        let parent = match self.parent.as_deref().map(str::trim) {
            Some(v) if v.is_empty() || v == "0" => None,
            Some(v) => Some(v.to_string()),
            None => None,
        };
        WxrComment {
            comment_id: self.id.trim().to_string(),
            post_id: self.post_id.trim().to_string(),
            author_name: self.author_name.trim().to_string(),
            author_email: self.author_email,
            author_url: self.author_url,
            content: self.content,
            parent_id: parent,
            status: self.approved.trim().to_string(),
            created_at: self.date.trim().to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_status_unknown_defaults_to_draft() {
        assert_eq!(map_status("weird"), MappedStatus::Draft);
    }

    #[test]
    fn mapped_skip_becomes_none() {
        assert_eq!(mapped_status_to_episode_status(MappedStatus::Skip), None);
    }
}
