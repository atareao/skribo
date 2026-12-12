//! Conversión de contenido HTML de WordPress a Markdown + precompilación HTML.
//!
//! Tarea 4 del change `wp-migrator`: se limpia el HTML de `content:encoded`
//! (comentarios de bloque de Gutenberg), se convierte a Markdown con `htmd`
//! y se precompila `content_html` reutilizando el pipeline público de
//! `crate::markdown::render_markdown` (comrak + syntect + ammonia). No se
//! reimplementa el pipeline de Markdown.

use super::ImportError;

/// Par (`content_md`, `content_html`) resultante de importar un contenido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertedContent {
    /// Markdown equivalente al HTML de WordPress.
    pub content_md: String,
    /// HTML precompilado y saneado desde `content_md`.
    pub content_html: String,
}

/// Convierte el HTML de WordPress (`content:encoded`) a Markdown y
/// precompila `content_html` con el pipeline de skribo.
///
/// - Elimina los comentarios de bloque de Gutenberg
///   (`<!-- wp:... -->` / `<!-- /wp:... -->`).
/// - Convierte con `htmd` (ver `Cargo.toml` para el motivo de la elección).
/// - Precompila con [`crate::markdown::render_markdown`], que sanea
///   (ammonia) y expande `{{gist:ID}}`/TOC.
///
/// # Errors
/// Devuelve [`ImportError::Conversion`] si la conversión HTML→Markdown falla.
pub fn convert_wordpress_html(html: &str) -> Result<ConvertedContent, ImportError> {
    let without_gutenberg = strip_gutenberg_comments(html);
    let content_md = htmd::convert(&without_gutenberg)
        .map_err(|err| ImportError::Conversion(err.to_string()))?;
    let rendered = crate::markdown::render_markdown(&content_md);
    Ok(ConvertedContent {
        content_md,
        content_html: rendered.html,
    })
}

/// Elimina los comentarios de bloque de Gutenberg (`<!-- wp:... -->` y
/// `<!-- /wp:... -->`), conservando cualquier otro comentario HTML.
///
/// Se implementa como scanner lineal (sin regex) para no añadir dependencias.
fn strip_gutenberg_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 4..];
        match after_open.find("-->") {
            Some(end) => {
                let body = &after_open[..end];
                if is_gutenberg_comment(body) {
                    // Descarta el comentario Gutenberg completo.
                } else {
                    out.push_str("<!--");
                    out.push_str(body);
                    out.push_str("-->");
                }
                rest = &after_open[end + 3..];
            }
            None => {
                // Comentario mal cerrado: conserva tal cual el resto.
                out.push_str(&rest[start..]);
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

fn is_gutenberg_comment(body: &str) -> bool {
    let trimmed = body.trim_start();
    let trimmed = trimmed.strip_prefix('/').unwrap_or(trimmed);
    trimmed.starts_with("wp:")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convierte_parrafos_y_encabezado_a_markdown_y_html() {
        let html = "<h2>Hola</h2><p>Primer párrafo.</p><p>Segundo párrafo.</p>";
        let converted = convert_wordpress_html(html).expect("conversión debe funcionar");

        // Markdown equivalente, sin HTML crudo.
        assert!(
            converted.content_md.contains("## Hola"),
            "content_md debe contener el encabezado en Markdown: {:?}",
            converted.content_md
        );
        assert!(converted.content_md.contains("Primer párrafo."));
        assert!(converted.content_md.contains("Segundo párrafo."));
        assert!(
            !converted.content_md.contains("<h2>"),
            "content_md no debe contener HTML crudo: {:?}",
            converted.content_md
        );
        assert!(!converted.content_md.contains("<p>"));

        // content_html precompilado y no vacío.
        assert!(!converted.content_html.is_empty());
        assert!(converted.content_html.contains("Hola"));
    }

    #[test]
    fn sana_script_y_atributos_de_evento_en_content_html() {
        let html = "<p>Hola</p><script>alert('x')</script>\
                    <img src=\"x\" onerror=\"alert(1)\">";
        let converted = convert_wordpress_html(html).expect("conversión debe funcionar");

        let lower = converted.content_html.to_ascii_lowercase();
        assert!(
            !lower.contains("<script"),
            "content_html no debe contener <script>: {:?}",
            converted.content_html
        );
        assert!(
            !lower.contains("onerror"),
            "content_html no debe contener atributos de evento: {:?}",
            converted.content_html
        );
    }

    #[test]
    fn elimina_comentarios_de_bloque_gutenberg() {
        let html = "<!-- wp:heading --><h2>Título</h2><!-- /wp:heading -->\
                    <!-- wp:paragraph --><p>Texto.</p><!-- /wp:paragraph -->";
        let converted = convert_wordpress_html(html).expect("conversión debe funcionar");

        assert!(
            !converted.content_md.contains("wp:"),
            "content_md no debe contener marcadores Gutenberg: {:?}",
            converted.content_md
        );
        assert!(
            !converted.content_md.contains("<!--"),
            "content_md no debe contener comentarios HTML: {:?}",
            converted.content_md
        );
        assert!(converted.content_md.contains("Título"));
        assert!(converted.content_md.contains("Texto."));
    }
}
