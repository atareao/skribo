//! Pipeline de Markdown: comrak (GFM) + syntect + ammonia.
//! Precompila `content_md` a `content_html` seguro al guardar.

use ammonia::Builder;
use comrak::plugins::syntect::SyntectAdapter;
use comrak::{markdown_to_html_with_plugins, ComrakOptions, ComrakPlugins};
use once_cell::sync::Lazy;
use std::collections::HashSet;

/// Entrada de la tabla de contenidos.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct TocEntry {
    pub level: u8,
    pub id: String,
    pub title: String,
}

/// Resultado del renderizado.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Rendered {
    pub html: String,
    pub toc: Vec<TocEntry>,
}

static SYNTECT_ADAPTER: Lazy<SyntectAdapter> = Lazy::new(|| SyntectAdapter::new(None));

fn comrak_options() -> ComrakOptions<'static> {
    let mut options = ComrakOptions::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    options.extension.tasklist = true;
    options.extension.superscript = false;
    options.extension.footnotes = true;
    options.extension.description_lists = true;
    options.extension.header_ids = Some(String::new());
    options.render.unsafe_ = false; // no raw HTML passthrough; we'll sanitize too
    options
}

/// Extrae entradas TOC de un HTML ya renderizado buscando encabezados con id.
/// Comrak con header_ids genera `<hN id="...">...</hN>`.
fn extract_toc(html: &str) -> Vec<TocEntry> {
    let mut toc = Vec::new();
    let mut rest = html;
    while let Some(start) = rest.find("<h") {
        let after_h = &rest[start + 2..];
        let Some(level_char) = after_h.chars().next() else {
            break;
        };
        if !('1'..='6').contains(&level_char) {
            rest = &rest[start + 2..];
            continue;
        }
        let level = level_char as u8 - b'0';
        let Some(gt_rel) = after_h.find('>') else {
            break;
        };
        let close_tag = format!("</h{}>", level);
        let content_start = gt_rel + 1;
        let Some(close_rel) = after_h[content_start..].find(&close_tag) else {
            rest = &after_h[gt_rel + 1..];
            continue;
        };
        let inner = &after_h[content_start..content_start + close_rel];
        let title = strip_html_tags(inner).trim().to_string();

        // El id puede estar en el encabezado o en un <a class="anchor" id="..."> hijo.
        let mut id: Option<String> = None;
        // 1) id en la etiqueta del encabezado
        let open_tag = &after_h[..gt_rel];
        if let Some(id_start) = open_tag.find("id=\"") {
            let id_rest = &open_tag[id_start + 4..];
            if let Some(id_end) = id_rest.find('"') {
                id = Some(id_rest[..id_end].to_string());
            }
        }
        // 2) id en un hijo <a ... id="...">
        if id.is_none() {
            if let Some(a_pos) = inner.find("<a") {
                let a_after = &inner[a_pos + 2..];
                if let Some(id_rel) = a_after.find("id=\"") {
                    let id_rest = &a_after[id_rel + 4..];
                    if let Some(id_end) = id_rest.find('"') {
                        id = Some(id_rest[..id_end].to_string());
                    }
                }
            }
        }
        // 3) fallback: slug del título
        if id.is_none() {
            id = Some(slugify(&title));
        }
        if let Some(id) = id {
            if !id.is_empty() && !title.is_empty() {
                toc.push(TocEntry { level, id, title });
            }
        }
        rest = &after_h[content_start + close_rel + close_tag.len()..];
    }
    toc
}

fn slugify(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_dash = false;
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if c.is_alphabetic() || c.is_numeric() {
            // Conserva unicode alfanumérico (acentos) como comrak
            out.push(c);
            last_dash = false;
        } else if (c == '-' || c == ' ' || c == '_') && !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

/// Expande `{{gist:ID}}` dentro de un fragmento de texto plano (sin etiquetas).
/// ID no válido (`[A-Za-z0-9_-]{1,128}` tras `trim`): el shortcode queda literal.
fn expand_gist_in_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{gist:") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 7..]; // after "{{gist:"
        if let Some(end) = after.find("}}") {
            let id = after[..end].trim();
            if is_safe_gist_id(id) {
                // Embed seguro: marcador con data-gist-id (sin scripts).
                out.push_str(&format!(
                    "<div class=\"opengist-embed\" data-gist-id=\"{}\"><a href=\"https://gist.local/{0}\" rel=\"noopener noreferrer\">Gist: {0}</a></div>",
                    html_escape_attr(id)
                ));
            } else {
                // Contrato definido: ID no válido → shortcode literal, sin expandir.
                out.push_str("{{gist:");
                out.push_str(&after[..end + 2]);
            }
            rest = &after[end + 2..];
        } else {
            out.push_str("{{gist:");
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// Expande shortcodes `{{gist:ID}}` sobre el HTML ya renderizado y saneado por
/// ammonia (bien formado, atributos entre comillas, `<` de texto escapado).
///
/// Solo se expande en **nodos de texto** que no estén dentro de `<code>`/`<pre>`
/// (ni `<script>`/`<style>`/`<textarea>`, por defensa). Nunca dentro de una
/// etiqueta (atributos) ni dentro de código: ahí el shortcode queda literal.
/// Así `` `{{gist:ID}}` ``, los bloques ``` y `[t](url "{{gist:ID}}")` no
/// producen HTML inválido ni embeds dentro de atributos/`code`.
fn expand_gist_shortcodes(html: &str) -> String {
    const RAW_TEXT_TAGS: [&str; 5] = ["code", "pre", "script", "style", "textarea"];
    const VOID_TAGS: [&str; 6] = ["br", "hr", "img", "input", "link", "meta"];

    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    let mut raw_depth: usize = 0;

    loop {
        // Texto hasta la próxima etiqueta (o fin).
        let text_end = rest.find('<').unwrap_or(rest.len());
        let text = &rest[..text_end];
        if raw_depth == 0 {
            out.push_str(&expand_gist_in_text(text));
        } else {
            out.push_str(text);
        }
        rest = &rest[text_end..];
        if rest.is_empty() {
            break;
        }

        // Comentario HTML: copiar tal cual, sin expandir dentro.
        if let Some(stripped) = rest.strip_prefix("<!--") {
            match stripped.find("-->") {
                Some(end) => {
                    let total = 4 + end + 3;
                    out.push_str(&rest[..total]);
                    rest = &rest[total..];
                    continue;
                }
                None => {
                    out.push_str(rest);
                    break;
                }
            }
        }

        // Etiqueta: buscar `>` respetando valores entrecomillados (atributos).
        let mut in_quote: Option<char> = None;
        let mut tag_end: Option<usize> = None;
        for (i, c) in rest.char_indices() {
            match in_quote {
                Some(q) if c == q => in_quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' => in_quote = Some(c),
                None if c == '>' => {
                    tag_end = Some(i + 1);
                    break;
                }
                None => {}
            }
        }
        let Some(tag_end) = tag_end else {
            // `<` sin cerrar: no debería ocurrir tras ammonia; copiar y salir.
            out.push_str(rest);
            break;
        };
        let tag = &rest[..tag_end];
        out.push_str(tag);
        rest = &rest[tag_end..];

        // Nombre de etiqueta y tipo (apertura/cierre/autocierre).
        let inner = tag
            .strip_prefix('<')
            .unwrap_or(tag)
            .strip_suffix('>')
            .unwrap_or(tag);
        let (closing, name_src) = match inner.strip_prefix('/') {
            Some(s) => (true, s),
            None => (false, inner),
        };
        let name_end = name_src
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(name_src.len());
        let name = &name_src[..name_end];
        if name.is_empty() {
            continue; // <!DOCTYPE ...>, <?...>, etc.
        }
        let self_closing = name_src.trim_end().ends_with('/');
        if closing {
            if RAW_TEXT_TAGS.iter().any(|t| name.eq_ignore_ascii_case(t)) {
                raw_depth = raw_depth.saturating_sub(1);
            }
        } else if !self_closing && RAW_TEXT_TAGS.iter().any(|t| name.eq_ignore_ascii_case(t)) {
            raw_depth += 1;
        } else if !self_closing && VOID_TAGS.iter().any(|t| name.eq_ignore_ascii_case(t)) {
            // Elementos vacíos: nunca contienen texto, no afectan a la profundidad.
        }
    }
    out
}

fn is_safe_gist_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn html_escape_attr(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn sanitize_html(html: &str) -> String {
    // Permitir ids en encabezados (anclas TOC) y clases/attrs de resaltado y gist.
    let mut allowed_tags: HashSet<&str> = ammonia::Builder::default().clone_tags();
    for t in [
        "h1", "h2", "h3", "h4", "h5", "h6", "pre", "code", "span", "div", "nav", "table", "thead",
        "tbody", "tr", "th", "td", "del", "ins", "hr", "br", "details", "summary", "sup", "sub",
        "dl", "dt", "dd", "input",
    ] {
        allowed_tags.insert(t);
    }

    let mut builder = Builder::default();
    builder.tags(allowed_tags);

    // Atributos genéricos permitidos
    let generic_attrs: HashSet<&str> = ["id", "class"].into_iter().collect();
    let mut tag_attrs: std::collections::HashMap<&str, HashSet<&str>> =
        std::collections::HashMap::new();
    for tag in [
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "pre",
        "code",
        "span",
        "div",
        "nav",
        "p",
        "a",
        "ul",
        "ol",
        "li",
        "table",
        "thead",
        "tbody",
        "tr",
        "th",
        "td",
        "del",
        "details",
        "summary",
        "sup",
        "sub",
        "dl",
        "dt",
        "dd",
        "blockquote",
        "section",
    ] {
        tag_attrs.insert(tag, generic_attrs.clone());
    }
    // atributos específicos
    tag_attrs
        .entry("a")
        .or_default()
        .extend(["href", "title", "target"]);
    tag_attrs
        .entry("img")
        .or_default()
        .extend(["src", "alt", "title", "width", "height", "loading"]);
    tag_attrs.entry("div").or_default().extend(["data-gist-id"]);
    tag_attrs
        .entry("input")
        .or_default()
        .extend(["type", "checked", "disabled"]);
    tag_attrs.entry("th").or_default().extend(["align"]);
    tag_attrs.entry("td").or_default().extend(["align"]);

    builder.tag_attributes(tag_attrs);
    // Permitir clases (syntect usa style inline a veces, pero también class; ammonia strips style by default which is fine)
    // Permitir enlaces relativos y https
    builder.link_rel(Some("noopener noreferrer"));

    builder.clean(html).to_string()
}

/// Renderiza Markdown a HTML seguro con TOC y expansión de shortcodes.
///
/// - GFM vía comrak.
/// - Resaltado de código vía syntect (integrado en comrak).
/// - Saneado anti-XSS vía ammonia.
/// - Expansión de `{{gist:ID}}` (OpenGist).
/// - TOC con anclas derivada de encabezados.
pub fn render_markdown(input: &str) -> Rendered {
    let options = comrak_options();
    let mut plugins = ComrakPlugins::default();
    plugins.render.codefence_syntax_highlighter = Some(&*SYNTECT_ADAPTER);

    let raw_html = markdown_to_html_with_plugins(input, &options, &plugins);
    let sanitized = sanitize_html(&raw_html);
    let expanded = expand_gist_shortcodes(&sanitized);
    let toc = extract_toc(&expanded);

    // Incluir TOC en el HTML si hay entradas. Desplegable nativo (<details>
    // cerrado por defecto, sin JS): el real de atareao.es no lleva TOC; el
    // desplegable da navegación en episodios largos sin ruido visual.
    let html = if toc.is_empty() {
        expanded
    } else {
        let toc_html = render_toc_html(&toc);
        format!(
            "<details class=\"toc\"><summary>Índice del contenido</summary>{}</details>\n{}",
            toc_html, expanded
        )
    };

    Rendered { html, toc }
}

fn render_toc_html(toc: &[TocEntry]) -> String {
    let mut out = String::from("<ul>");
    for entry in toc {
        out.push_str(&format!(
            "<li class=\"toc-level-{}\"><a href=\"#{}\">{}</a></li>",
            entry.level,
            html_escape_attr(&entry.id),
            html_escape_content(&entry.title)
        ));
    }
    out.push_str("</ul>");
    out
}

fn html_escape_content(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_anti_xss_removes_script_and_onerror() {
        let md = "# Hola\n\n<script>alert('xss')</script>\n\n<img src=\"x\" onerror=\"alert(1)\">\n\nTexto normal.\n";
        let rendered = render_markdown(md);

        assert!(
            !rendered.html.contains("<script"),
            "script tag must be removed: {}",
            rendered.html
        );
        assert!(
            !rendered.html.contains("onerror"),
            "onerror attribute must be removed: {}",
            rendered.html
        );
        assert!(rendered.html.contains("Texto normal."));
    }

    #[test]
    fn test_toc_and_gist_expansion() {
        let md = "# Título principal\n\n## Sección uno\n\nContenido.\n\n## Sección dos\n\nAquí un gist: {{gist:abc123}}\n\nMás texto.\n";
        let rendered = render_markdown(md);

        assert!(!rendered.toc.is_empty(), "TOC should not be empty");
        assert!(
            rendered.html.contains("id=\""),
            "headers should have id anchors: {}",
            rendered.html
        );
        let toc_titles: Vec<&str> = rendered.toc.iter().map(|e| e.title.as_str()).collect();
        assert!(
            toc_titles.iter().any(|t| t.contains("Sección uno")),
            "TOC should include section one: {:?}",
            toc_titles
        );
        assert!(
            toc_titles.iter().any(|t| t.contains("Sección dos")),
            "TOC should include section two: {:?}",
            toc_titles
        );
        assert!(
            !rendered.html.contains("{{gist:abc123}}"),
            "gist shortcode must be expanded: {}",
            rendered.html
        );
        assert!(
            rendered.html.contains("abc123"),
            "gist embed should reference the gist id: {}",
            rendered.html
        );
    }

    #[test]
    fn test_toc_is_collapsible_details() {
        let md = "# Título\n\n## Sección uno\n\nContenido.\n\n## Sección dos\n\nMás.\n";
        let rendered = render_markdown(md);
        // El TOC va en un <details> cerrado por defecto (desplegable nativo,
        // sin JS). El real de atareao.es no lleva TOC; el desplegable es el
        // término medio acordado (navegación en episodios largos sin ruido).
        assert!(
            rendered.html.contains("<details class=\"toc\">"),
            "TOC en <details class=\"toc\">: {}",
            rendered.html
        );
        assert!(
            rendered.html.contains("<summary>"),
            "TOC con <summary>: {}",
            rendered.html
        );
        assert!(
            !rendered.html.contains("<details class=\"toc\" open"),
            "TOC cerrado por defecto (sin attribute open): {}",
            rendered.html
        );
        assert!(
            !rendered.html.contains("<nav class=\"toc\">"),
            "no se usa ya <nav class=\"toc\">: {}",
            rendered.html
        );
        // Las entradas del TOC se conservan dentro del details.
        assert!(
            rendered.html.contains("Sección uno") && rendered.html.contains("Sección dos"),
            "entradas del TOC presentes: {}",
            rendered.html
        );
    }

    #[test]
    fn test_gfm_and_code_highlighting() {
        let md = "# Demo\n\n| A | B |\n|---|---|\n| 1 | 2 |\n\n~~tachado~~\n\n```rust\nfn main() {\n    println!(\"hola\");\n}\n```\n";
        let rendered = render_markdown(md);

        assert!(
            rendered.html.contains("<table"),
            "GFM table expected: {}",
            rendered.html
        );
        assert!(
            rendered.html.contains("tachado"),
            "content expected: {}",
            rendered.html
        );
        assert!(
            rendered.html.contains("<pre"),
            "code block expected: {}",
            rendered.html
        );
        assert!(
            rendered.html.contains("main"),
            "code content expected: {}",
            rendered.html
        );
    }

    #[test]
    fn test_render_is_deterministic() {
        let md = "# Hola\n\nUn párrafo.";
        let a = render_markdown(md);
        let b = render_markdown(md);
        assert_eq!(a, b);
    }

    // --- {{gist:ID}}: solo en nodos de texto fuera de code/pre y atributos ---

    #[test]
    fn test_gist_in_paragraph_expands() {
        let rendered = render_markdown("Un gist: {{gist:abc123}}\n");
        assert!(
            rendered.html.contains("opengist-embed"),
            "paragraph gist must expand: {}",
            rendered.html
        );
        assert!(rendered.html.contains("data-gist-id=\"abc123\""));
    }

    #[test]
    fn test_gist_in_link_title_attribute_not_expanded() {
        let md = "[t](https://e.example \"{{gist:abc123}}\")\n";
        let rendered = render_markdown(md);
        assert!(
            !rendered.html.contains("opengist-embed"),
            "gist inside attribute must NOT expand: {}",
            rendered.html
        );
        assert!(
            rendered.html.contains("title=\"{{gist:abc123}}\""),
            "literal shortcode stays in title attribute: {}",
            rendered.html
        );
    }

    #[test]
    fn test_gist_in_inline_code_not_expanded() {
        let rendered = render_markdown("Mira `{{gist:abc123}}` aquí.\n");
        assert!(
            !rendered.html.contains("opengist-embed"),
            "gist inside <code> must NOT expand: {}",
            rendered.html
        );
        assert!(
            rendered.html.contains("{{gist:abc123}}"),
            "literal shortcode stays in code: {}",
            rendered.html
        );
    }

    #[test]
    fn test_gist_in_fenced_code_block_not_expanded() {
        let rendered = render_markdown("```\n{{gist:abc123}}\n```\n");
        assert!(
            !rendered.html.contains("opengist-embed"),
            "gist inside fenced block must NOT expand: {}",
            rendered.html
        );
    }

    #[test]
    fn test_gist_invalid_ids_not_expanded() {
        let long_id = "a".repeat(129);
        let cases = [
            "{{gist:a<b}}".to_string(),
            "{{gist:a b}}".to_string(),
            "{{gist:..}}".to_string(),
            "{{gist:a\"b}}".to_string(),
            "{{gist:a/b}}".to_string(),
            format!("{{{{gist:{long_id}}}}}"),
        ];
        for shortcode in &cases {
            let rendered = render_markdown(&format!("Texto {shortcode} fin.\n"));
            assert!(
                !rendered.html.contains("opengist-embed"),
                "invalid gist id must not expand: {shortcode} -> {}",
                rendered.html
            );
        }
        // Contrato definido: ID inválido queda como texto literal (escapado si procede).
        let rendered = render_markdown("Texto {{gist:a/b}} fin.\n");
        assert!(
            rendered.html.contains("{{gist:a/b}}"),
            "invalid id stays literal: {}",
            rendered.html
        );
    }

    #[test]
    fn test_gist_invalid_id_max_length_boundary() {
        // 128 caracteres es el máximo válido y sí expande.
        let id128 = "a".repeat(128);
        let rendered = render_markdown(&format!("{{{{gist:{id128}}}}}\n"));
        assert!(
            rendered.html.contains("opengist-embed"),
            "128-char id must expand: {}",
            rendered.html
        );
    }

    // --- Link con comillas rotas (regresión) ---

    /// ¿Alguna etiqueta emitida contiene `needle` (p. ej. un atributo peligroso)?
    /// El texto literal fuera de etiquetas no cuenta: no es ejecutable.
    fn html_tag_contains(html: &str, needle: &str) -> bool {
        let mut rest = html;
        while let Some(start) = rest.find('<') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('>') else { break };
            if after[..end].contains(needle) {
                return true;
            }
            rest = &after[end + 1..];
        }
        false
    }

    #[test]
    fn test_broken_quote_link_no_onclick_handler() {
        let rendered = render_markdown("[x](https://e.example\" onclick=\"alert(1))\n");
        assert!(
            !html_tag_contains(&rendered.html, "onclick="),
            "no executable onclick handler attribute: {}",
            rendered.html
        );
        assert!(
            !rendered.html.contains("<script"),
            "no script tag: {}",
            rendered.html
        );
        // Salida estructuralmente sana: comillas equilibradas en cada etiqueta emitida.
        assert_eq!(
            rendered.html.matches('"').count() % 2,
            0,
            "quotes must be balanced: {}",
            rendered.html
        );
    }

    // --- Anti-XSS explícito ---

    #[test]
    fn test_xss_javascript_link_neutralized() {
        let rendered = render_markdown("[click](javascript:alert(1))\n");
        assert!(
            !rendered.html.contains("javascript:"),
            "javascript: href must be neutralized: {}",
            rendered.html
        );
    }

    #[test]
    fn test_xss_javascript_image_neutralized() {
        let rendered = render_markdown("![img](javascript:alert(1))\n");
        assert!(
            !rendered.html.contains("javascript:"),
            "javascript: src must be neutralized: {}",
            rendered.html
        );
    }

    #[test]
    fn test_xss_data_url_neutralized() {
        let link =
            render_markdown("[x](data:text/html;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==)\n");
        assert!(
            !html_tag_contains(&link.html, "href=\"data:"),
            "data: href must be neutralized: {}",
            link.html
        );
        assert!(!link.html.contains("<script"));
        let img =
            render_markdown("![x](data:text/html;base64,PHNjcmlwdD5hbGVydCgxKTwvc2NyaXB0Pg==)\n");
        assert!(
            !html_tag_contains(&img.html, "src=\"data:"),
            "data: src must be neutralized: {}",
            img.html
        );
        let svg = render_markdown("![x](data:image/svg+xml,<svg onload=alert(1)>)\n");
        assert!(
            !html_tag_contains(&svg.html, "src=\"data:"),
            "data: svg src must be neutralized: {}",
            svg.html
        );
        assert!(!html_tag_contains(&svg.html, "onload="));
    }

    #[test]
    fn test_xss_script_tag_and_handlers_removed() {
        let md = "Antes.\n\n<script>alert('xss')</script>\n\n<img src=\"x\" onerror=\"alert(1)\">\n\n![a](x.png\" onerror=\"alert(2))\n\nDespués.\n";
        let rendered = render_markdown(md);
        assert!(!rendered.html.contains("<script"), "{}", rendered.html);
        assert!(
            !html_tag_contains(&rendered.html, "onerror="),
            "{}",
            rendered.html
        );
        assert!(rendered.html.contains("Antes."));
        assert!(rendered.html.contains("Después."));
    }

    #[test]
    fn test_safe_content_survives_sanitization() {
        let md = "# Título\n\nTexto con **negrita**, *cursiva* y [enlace](https://e.example \"título\").\n\n- uno\n- dos\n\n```rust\nfn main() {}\n```\n";
        let rendered = render_markdown(md);
        assert!(rendered.html.contains("<h1"), "{}", rendered.html);
        assert!(
            rendered.html.contains("<strong>negrita</strong>"),
            "{}",
            rendered.html
        );
        assert!(
            rendered.html.contains("href=\"https://e.example\""),
            "{}",
            rendered.html
        );
        assert!(
            rendered.html.contains("title=\"título\""),
            "{}",
            rendered.html
        );
        assert!(rendered.html.contains("<li>uno</li>"), "{}", rendered.html);
        assert!(rendered.html.contains("<pre"), "{}", rendered.html);
        // syntect envuelve tokens en <span>: "fn" y "main" no son contiguos.
        assert!(rendered.html.contains("main"), "{}", rendered.html);
    }
}
