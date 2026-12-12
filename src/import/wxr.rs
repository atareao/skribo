//! Parser WXR (WordPress eXtended RSS) por streaming y mapeo de tipos/estados.

use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

use crate::content::models::PostStatus;
use crate::content::models::PostType;

use super::{ImportError, WxrItem, WxrTerm};

/// Resultado del mapeo de estado de WordPress.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappedStatus {
    /// Publicado en skribo.
    Published,
    /// Borrador en skribo.
    Draft,
    /// El ítem debe omitirse (trash/auto-draft/inherit).
    Skip,
}

/// Mapea un `wp:post_type` de WordPress al `PostType` de skribo.
///
/// - `post` → `Post`
/// - `page` → `Page`
/// - Si `custom_map` contiene el tipo, se usa el valor mapeado (debe ser un
///   nombre de `PostType` válido: `post`, `page`, `tutorial`, `chapter`,
///   `podcast`, `software`, `note`); si el valor mapeado no es reconocido, se
///   usa `Post` por defecto.
/// - Cualquier otro tipo no mapeado → `Post` (por defecto).
pub fn map_post_type(wp_type: &str, custom_map: &HashMap<String, String>) -> PostType {
    let normalized = wp_type.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "post" => return PostType::Post,
        "page" => return PostType::Page,
        _ => {}
    }

    if let Some(mapped) = custom_map.get(normalized.as_str()) {
        if let Ok(post_type) = mapped.trim().to_ascii_lowercase().parse::<PostType>() {
            return post_type;
        }
    }

    PostType::Post
}

/// Mapea un `wp:status` de WordPress al estado/disposición de importación.
///
/// - `publish` → `Published`
/// - `draft` / `pending` / `future` / `private` → `Draft`
/// - `trash` / `auto-draft` / `inherit` → `Skip`
/// - Cualquier otro estado desconocido → `Draft` (conservador).
pub fn map_status(wp_status: &str) -> MappedStatus {
    match wp_status.trim().to_ascii_lowercase().as_str() {
        "publish" => MappedStatus::Published,
        "draft" | "pending" | "future" | "private" => MappedStatus::Draft,
        "trash" | "auto-draft" | "inherit" => MappedStatus::Skip,
        _ => MappedStatus::Draft,
    }
}

/// Convierte un [`MappedStatus`] al [`PostStatus`] de skribo.
///
/// Devuelve `None` cuando el ítem debe omitirse (`Skip`).
pub fn mapped_status_to_post_status(status: MappedStatus) -> Option<PostStatus> {
    match status {
        MappedStatus::Published => Some(PostStatus::Published),
        MappedStatus::Draft => Some(PostStatus::Draft),
        MappedStatus::Skip => None,
    }
}

/// Parsea un fichero WXR y devuelve los ítems encontrados (en orden).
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

    loop {
        match xml.read_event_into(&mut buf)? {
            Event::Start(ref e) => {
                let name = e.name();
                let name_ref = name.as_ref();
                if name_ref == b"item" && current.is_none() {
                    current = Some(WxrItemBuilder::default());
                } else if current.is_some() {
                    if in_postmeta {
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
                if in_meta_key || in_meta_value {
                    meta_text.push_str(&text);
                } else if current_field.is_some() {
                    field_text.push_str(&text);
                }
            }
            Event::CData(ref e) => {
                // En quick-xml 0.36 el decode de BytesCData es crate-private;
                // el contenido CDATA no tiene escapes XML, así que UTF-8 directo es seguro.
                let text = String::from_utf8_lossy(e.as_ref()).into_owned();
                if in_meta_key || in_meta_value {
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
                } else if let Some(item) = current.as_mut() {
                    if in_postmeta {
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
                                    if k.trim() == "_thumbnail_id" {
                                        let v = v.trim().to_string();
                                        if !v.is_empty() {
                                            item.thumbnail_id = Some(v);
                                        }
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
    terms: Vec<WxrTerm>,
    thumbnail_id: Option<String>,
    attachment_url: Option<String>,
}

impl WxrItemBuilder {
    fn build(self) -> WxrItem {
        WxrItem {
            post_id: self.post_id,
            post_type: self.post_type,
            title: self.title,
            slug: self.slug,
            content_html_raw: self.content_html_raw,
            status: self.status,
            post_date: self.post_date,
            link: self.link,
            terms: self.terms,
            thumbnail_id: self.thumbnail_id,
            attachment_url: self.attachment_url,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_post_type_defaults_to_post() {
        let empty: HashMap<String, String> = HashMap::new();
        assert_eq!(map_post_type("unknown", &empty), PostType::Post);
    }

    #[test]
    fn map_status_unknown_defaults_to_draft() {
        assert_eq!(map_status("weird"), MappedStatus::Draft);
    }

    #[test]
    fn mapped_skip_becomes_none() {
        assert_eq!(mapped_status_to_post_status(MappedStatus::Skip), None);
    }
}
