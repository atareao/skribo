//! Motor MiniJinja: construcción del `Environment` con plantillas embebidas
//! y autoescape HTML activado. `content_html` (ya saneado con ammonia en
//! Fase 2) se inserta con `|safe` en las plantillas de detalle.
//!
//! Justificación MiniJinja (docs.rs minijinja 2.11 Environment):
//! `Environment::new()` + `add_template_owned` (feature loader) permite
//! plantillas owned desde RustEmbed; `set_auto_escape_callback` fuerza
//! `AutoEscape::Html` para `.html`; el filtro `safe` evita re-escape del
//! HTML precompilado. La feature `json` se habilita para el filtro `tojson`
//! disponible, aunque el JSON-LD se serializa en Rust con serde_json.

use minijinja::{AutoEscape, Environment};
use rust_embed::RustEmbed;

use crate::error::{AppError, AppResult};

/// Plantillas públicas embebidas (templates/).
#[derive(RustEmbed)]
#[folder = "templates/"]
pub struct TemplateAssets;

/// Assets públicos embebidos (static/).
#[derive(RustEmbed)]
#[folder = "static/"]
pub struct PublicAssets;

pub fn build_environment() -> AppResult<Environment<'static>> {
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_name| AutoEscape::Html);
    for file in TemplateAssets::iter() {
        let name = file.as_ref();
        if let Some(content) = TemplateAssets::get(name) {
            let source = String::from_utf8_lossy(&content.data).into_owned();
            env.add_template_owned(name.to_string(), source)
                .map_err(|e| AppError::Internal(format!("plantilla {name}: {e}")))?;
        }
    }
    Ok(env)
}

pub fn render_template(
    env: &Environment<'static>,
    name: &str,
    ctx: &serde_json::Value,
) -> AppResult<String> {
    let tmpl = env
        .get_template(name)
        .map_err(|e| AppError::Internal(format!("plantilla {name} no encontrada: {e}")))?;
    tmpl.render(ctx)
        .map_err(|e| AppError::Internal(format!("render {name}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn environment_builds_with_embedded_base_template() {
        let env = build_environment().expect("env");
        assert!(env.get_template("base.html").is_ok());
        assert!(env.get_template("home.html").is_ok());
        assert!(env.get_template("detail.html").is_ok());
    }
}
