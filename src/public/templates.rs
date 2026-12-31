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

use std::collections::HashMap;
use std::sync::Arc;

use arc_swap::ArcSwap;
use minijinja::{AutoEscape, Environment};
use rust_embed::RustEmbed;
use tracing::warn;

use crate::db::{Database, ReadPool};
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

/// Nombres de las plantillas embebidas (allowlist cerrada), ordenados.
pub fn embedded_template_names() -> Vec<String> {
    let mut names: Vec<String> = TemplateAssets::iter().map(|f| f.to_string()).collect();
    names.sort();
    names
}

/// ¿Pertenece `name` a la allowlist de plantillas embebidas?
pub fn is_allowlisted(name: &str) -> bool {
    TemplateAssets::get(name).is_some()
}

/// Plantillas de detalle seleccionables como override por episodio/post
/// (`episodes.template`). Subconjunto cerrado de la allowlist: excluye
/// `base.html`, `home.html`, `search.html`, `series.html`, `episode.html`
/// (solo fallback de render), `page.html`, `contact.html` y `404.html`,
/// que no son render de detalle de un episodio.
pub const SELECTABLE_DETAIL_TEMPLATES: &[&str] =
    &["post.html", "podcast.html", "show.html", "detail.html"];

/// ¿Es `name` una plantilla de detalle seleccionable como `episodes.template`?
/// Solo comprueba el subconjunto embebido; para el criterio completo
/// (subconjunto ∪ ad-hoc existente) véase [`TemplateStore::is_selectable`].
pub fn is_selectable_template(name: &str) -> bool {
    SELECTABLE_DETAIL_TEMPLATES.contains(&name)
}

/// Plantillas de landing seleccionables como `series.template`. Subconjunto
/// cerrado de la allowlist: solo `series.html` (las demás embebidas no son
/// render de landing de serie).
pub const SELECTABLE_SERIES_TEMPLATES: &[&str] = &["series.html"];

/// ¿Es `name` una plantilla seleccionable como `series.template`?
/// Solo comprueba el subconjunto embebido; para el criterio completo
/// (subconjunto ∪ ad-hoc existente) véase [`TemplateStore::is_selectable_series`].
pub fn is_selectable_series_template(name: &str) -> bool {
    SELECTABLE_SERIES_TEMPLATES.contains(&name)
}

/// ¿Es `name` un nombre válido para una plantilla ad-hoc nueva?
/// Patrón `^[a-z0-9]+(?:[-_][a-z0-9]+)*\.html$`, máx. 80 caracteres,
/// sin separadores de ruta ni `..` (implementado a mano, sin regex).
pub fn is_valid_custom_template_name(name: &str) -> bool {
    if name.is_empty() || name.len() > 80 {
        return false;
    }
    let Some(stem) = name.strip_suffix(".html") else {
        return false;
    };
    if stem.is_empty() {
        return false;
    }
    let mut segment_len = 0usize;
    for ch in stem.chars() {
        if ch == '-' || ch == '_' {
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

/// Source embebido actual de una plantilla (el «original» inmutable).
pub fn embedded_source(name: &str) -> Option<String> {
    TemplateAssets::get(name).map(|content| String::from_utf8_lossy(&content.data).into_owned())
}

fn embedded_sources() -> HashMap<String, String> {
    embedded_template_names()
        .into_iter()
        .filter_map(|name| embedded_source(&name).map(|s| (name, s)))
        .collect()
}

fn build_env_from_sources(
    sources: &HashMap<String, String>,
) -> Result<Environment<'static>, String> {
    let mut env = Environment::new();
    env.set_auto_escape_callback(|_name| AutoEscape::Html);
    let mut names: Vec<&String> = sources.keys().collect();
    names.sort();
    for name in names {
        env.add_template_owned(name.clone(), sources[name].clone())
            .map_err(|e| format!("plantilla {name}: {e}"))?;
    }
    // Forzar compilación de todas (resuelve extends/include) para detectar
    // referencias rotas además de la sintaxis de cada fuente.
    for name in sources.keys() {
        env.get_template(name)
            .map_err(|e| format!("plantilla {name}: {e}"))?;
    }
    Ok(env)
}

/// Overrides que realmente compilan sobre la base embebida, de forma
/// incremental y en fixpoint multipasada: cada override se prueba con los
/// ya aceptados; si depende de otro override que aparece después en orden
/// alfabético (p. ej. `landing.html` extiende `layout.html`), se reintenta
/// en pasadas sucesivas hasta que no haya progreso. Los que siguen sin
/// compilar en el punto fijo se descartan con warn (fallback embebido para
/// las embebidas; fuera del entorno para las ad-hoc). Se aceptan overrides
/// de embebidas y de ad-hoc con nombre válido; cualquier otro nombre
/// presente en BD se ignora.
fn effective_sources(overrides: &[(String, String)]) -> HashMap<String, String> {
    let mut pending: Vec<(String, String)> = overrides
        .iter()
        .filter(|(name, _)| is_allowlisted(name) || is_valid_custom_template_name(name))
        .cloned()
        .collect();
    pending.sort_by(|a, b| a.0.cmp(&b.0));

    let mut accepted: HashMap<String, String> = HashMap::new();
    loop {
        let mut progress = false;
        let mut next_pending: Vec<(String, String)> = Vec::new();
        for (name, source) in pending {
            if accepted.contains_key(&name) {
                continue;
            }
            let mut candidate = embedded_sources();
            for (n, s) in &accepted {
                candidate.insert(n.clone(), s.clone());
            }
            candidate.insert(name.clone(), source.clone());
            match build_env_from_sources(&candidate) {
                Ok(_) => {
                    accepted.insert(name.clone(), source.clone());
                    progress = true;
                }
                Err(_) => {
                    // Puede fallar por dependencia aún no aceptada: reintentar
                    // en la siguiente pasada (se avisará solo si queda al final).
                    next_pending.push((name, source));
                }
            }
        }
        pending = next_pending;
        if !progress || pending.is_empty() {
            break;
        }
    }

    // Lo que no entró en el punto fijo es realmente inválido/corrupto.
    for (name, source) in &pending {
        let mut candidate = embedded_sources();
        for (n, s) in &accepted {
            candidate.insert(n.clone(), s.clone());
        }
        candidate.insert(name.clone(), source.clone());
        if let Err(e) = build_env_from_sources(&candidate) {
            warn!(template = %name, error = %e, "plantilla de BD inválida; se descarta del entorno (fallback embebido si aplica)");
        }
    }

    accepted
}

/// Entorno efectivo tolerante: embebidos + overrides válidos de BD.
/// Nunca falla por un override corrupto (se descarta con warn).
pub fn build_effective_environment(
    overrides: &[(String, String)],
) -> AppResult<Environment<'static>> {
    let accepted = effective_sources(overrides);
    let mut sources = embedded_sources();
    for (name, source) in accepted {
        sources.insert(name, source);
    }
    build_env_from_sources(&sources).map_err(AppError::Internal)
}

/// Valida estrictamente el entorno candidato completo (embebidos +
/// overrides vigentes efectivos + source propuesto). Devuelve el detalle
/// del error MiniJinja si no compila.
pub fn validate_candidate(
    overrides: &[(String, String)],
    proposed_name: &str,
    proposed_source: &str,
) -> Result<(), String> {
    let accepted = effective_sources(overrides);
    let mut sources = embedded_sources();
    for (name, source) in accepted {
        sources.insert(name, source);
    }
    sources.insert(proposed_name.to_string(), proposed_source.to_string());
    build_env_from_sources(&sources).map(|_| ())
}

/// Construye el entorno candidato (embebidos + overrides efectivos +
/// source propuesto) para preview/validación estricta.
pub fn build_candidate_environment(
    overrides: &[(String, String)],
    proposed_name: &str,
    proposed_source: &str,
) -> Result<Environment<'static>, String> {
    let accepted = effective_sources(overrides);
    let mut sources = embedded_sources();
    for (name, source) in accepted {
        sources.insert(name, source);
    }
    sources.insert(proposed_name.to_string(), proposed_source.to_string());
    build_env_from_sources(&sources)
}

/// Almacén recargable de plantillas públicas (patrón `SettingsStore`):
/// `ArcSwap<Environment>` con embebidos como base y overrides de BD
/// aplicados en caliente; override inválido → warn + fallback embebido.
#[derive(Clone)]
pub struct TemplateStore {
    env: Arc<ArcSwap<Environment<'static>>>,
    pub read_pool: ReadPool,
    /// Serializa validate+publish+reload para evitar divergencia DB/runtime
    /// entre mutaciones concurrentes (dos requests que validan contra el
    /// mismo snapshot y luego hacen reload en orden distinto).
    mutation_lock: Arc<tokio::sync::Mutex<()>>,
}

impl TemplateStore {
    /// Crea el store y carga los overrides vigentes de BD (best-effort:
    /// un override corrupto o el fallo de lectura nunca impiden el arranque).
    pub async fn new(db: &Database) -> AppResult<Self> {
        let store = Self {
            env: Arc::new(ArcSwap::from_pointee(build_environment()?)),
            read_pool: db.read_pool.clone(),
            mutation_lock: Arc::new(tokio::sync::Mutex::new(())),
        };
        let _ = store.load().await;
        Ok(store)
    }

    /// Carga overrides desde BD (`read_pool`) y hace swap atómico.
    /// Ante error de BD o de compilación de overrides se conserva el
    /// entorno embebido vigente (warn), nunca un error de arranque.
    pub async fn load(&self) -> AppResult<()> {
        match crate::content::templates::current_overrides(&self.read_pool).await {
            Ok(overrides) => match build_effective_environment(&overrides) {
                Ok(env) => {
                    self.env.store(Arc::new(env));
                }
                Err(e) => {
                    warn!(error = %e, "no se pudo construir el entorno con overrides; se conserva el embebido");
                }
            },
            Err(e) => {
                warn!(error = %e, "no se pudieron leer overrides de plantillas; se conserva el embebido");
            }
        }
        Ok(())
    }

    /// Recarga atómicamente los overrides desde BD (tras cada mutación).
    pub async fn reload(&self) -> AppResult<()> {
        self.load().await
    }

    /// Entorno vigente para renderizar (lectura atómica).
    pub fn get(&self) -> Arc<Environment<'static>> {
        self.env.load_full()
    }

    /// Overrides vigentes crudos de BD (incluye corruptos; para validar
    /// candidatos y preview con el criterio estricto de `validate_candidate`).
    pub async fn current_overrides(&self) -> AppResult<Vec<(String, String)>> {
        crate::content::templates::current_overrides(&self.read_pool).await
    }

    /// ¿Es `name` seleccionable como `episodes.template` de un episodio?
    /// Criterio completo (#73, #116): subconjunto embebido de detalle
    /// ([`is_selectable_template`]) ∪ ad-hoc existente en BD.
    pub async fn is_selectable(&self, name: &str) -> AppResult<bool> {
        if is_selectable_template(name) {
            return Ok(true);
        }
        crate::content::templates::exists_custom_template(&self.read_pool, name).await
    }

    /// ¿Es `name` seleccionable como `series.template` (landing de serie)?
    /// Criterio completo (#116): subconjunto embebido
    /// ([`is_selectable_series_template`]) ∪ ad-hoc existente en BD.
    pub async fn is_selectable_series(&self, name: &str) -> AppResult<bool> {
        if is_selectable_series_template(name) {
            return Ok(true);
        }
        crate::content::templates::exists_custom_template(&self.read_pool, name).await
    }

    /// Lock que serializa validate+publish+reload de una mutación.
    ///
    /// Sin él, dos mutaciones concurrentes pueden validar contra el mismo
    /// snapshot y hacer reload en orden inverso, dejando el entorno
    /// recargado en fallback embebido para la plantilla publicada mientras
    /// la BD la marca vigente (divergencia DB/runtime silenciosa).
    /// El guard se mantiene durante los `await` de publish/reload a
    /// propósito: es un `tokio::sync::Mutex`, diseñado para eso.
    pub async fn lock_mutation(&self) -> tokio::sync::MutexGuard<'_, ()> {
        self.mutation_lock.lock().await
    }

    /// Verifica tras el reload que `expected_source` quedó efectivamente
    /// activo para `name` (override aceptado o fallback embebido idéntico).
    /// Defensa ante escrituras externas a la API que el lock no puede ver.
    pub async fn published_is_active(&self, name: &str, expected_source: &str) -> AppResult<bool> {
        let overrides = self.current_overrides().await?;
        Ok(effective_source(&overrides, name).as_deref() == Some(expected_source))
    }
}

/// Source efectivo de `name`: override de BD aceptado o, en su defecto,
/// el embebido (mismo criterio de fallback que el entorno en runtime).
pub fn effective_source(overrides: &[(String, String)], name: &str) -> Option<String> {
    effective_sources(overrides)
        .get(name)
        .cloned()
        .or_else(|| embedded_source(name))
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

    async fn migrated_db() -> (Database, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::new(&dir.path().join("test.db")).await.unwrap();
        db.migrate().await.unwrap();
        (db, dir)
    }

    #[test]
    fn allowlist_is_exactly_the_thirteen_embedded_templates() {
        let names = embedded_template_names();
        assert_eq!(names.len(), 13, "allowlist: {names:?}");
        for expected in [
            "404.html",
            "base.html",
            "blog.html",
            "contact.html",
            "detail.html",
            "episode.html",
            "home.html",
            "page.html",
            "podcast.html",
            "post.html",
            "search.html",
            "series.html",
            "show.html",
        ] {
            assert!(names.iter().any(|n| n == expected), "falta {expected}");
            assert!(is_allowlisted(expected));
        }
        assert!(!is_allowlisted("evil.html"));
        assert!(!is_allowlisted("../base.html"));
    }

    #[test]
    fn selectable_detail_templates_are_exactly_the_detail_subset() {
        assert_eq!(
            SELECTABLE_DETAIL_TEMPLATES,
            &["post.html", "podcast.html", "show.html", "detail.html"]
        );
        for name in SELECTABLE_DETAIL_TEMPLATES {
            assert!(is_selectable_template(name), "{name}");
            assert!(is_allowlisted(name), "{name}");
        }
        // No son render de detalle: nunca seleccionables como episodes.template.
        for excluded in [
            "base.html",
            "home.html",
            "search.html",
            "series.html",
            "episode.html",
            "page.html",
            "contact.html",
            "404.html",
            "evil.html",
            "../base.html",
            "",
        ] {
            assert!(!is_selectable_template(excluded), "{excluded}");
        }
    }

    #[test]
    fn selectable_series_templates_are_exactly_the_series_subset() {
        assert_eq!(SELECTABLE_SERIES_TEMPLATES, &["series.html"]);
        for name in SELECTABLE_SERIES_TEMPLATES {
            assert!(is_selectable_series_template(name), "{name}");
            assert!(is_allowlisted(name), "{name}");
        }
        // No son render de landing de serie: nunca seleccionables como series.template.
        for excluded in [
            "base.html",
            "home.html",
            "search.html",
            "post.html",
            "podcast.html",
            "show.html",
            "detail.html",
            "episode.html",
            "page.html",
            "contact.html",
            "404.html",
            "evil.html",
            "",
        ] {
            assert!(!is_selectable_series_template(excluded), "{excluded}");
        }
    }

    #[tokio::test]
    async fn store_without_overrides_serves_embedded_templates() {
        let (db, _dir) = migrated_db().await;
        let store = TemplateStore::new(&db).await.unwrap();
        let env = store.get();
        for name in embedded_template_names() {
            assert!(env.get_template(&name).is_ok(), "compila {name}");
        }
        let html = render_template(
            &env,
            "home.html",
            &serde_json::json!({ "site_name": "S", "posts": [] }),
        )
        .unwrap();
        assert!(html.contains("No hay publicaciones todavía."), "{html}");
    }

    #[tokio::test]
    async fn valid_override_applies_after_reload_without_restart() {
        let (db, _dir) = migrated_db().await;
        let store = TemplateStore::new(&db).await.unwrap();

        crate::content::templates::publish_version(
            &db.write_pool,
            "home.html",
            "CUSTOM {{ site_name }}{% if posts %}x{% endif %}",
            None,
            None,
        )
        .await
        .unwrap();
        store.reload().await.unwrap();

        let env = store.get();
        let html = render_template(
            &env,
            "home.html",
            &serde_json::json!({ "site_name": "MiSitio", "posts": [] }),
        )
        .unwrap();
        assert!(html.contains("CUSTOM MiSitio"), "{html}");
    }

    #[tokio::test]
    async fn corrupt_override_in_db_falls_back_to_embedded_without_startup_error() {
        let (db, _dir) = migrated_db().await;
        // Inserta un override corrupto saltándose la validación de la API.
        let version_id = sqlx::query(
            "INSERT INTO template_versions (template_name, version, source) VALUES ('home.html', 1, '{{')",
        )
        .execute(&db.write_pool)
        .await
        .unwrap()
        .last_insert_rowid();
        sqlx::query("INSERT INTO templates (name, current_version_id) VALUES ('home.html', ?)")
            .bind(version_id)
            .execute(&db.write_pool)
            .await
            .unwrap();

        // El arranque NO debe fallar: fallback al embebido.
        let store = TemplateStore::new(&db).await.unwrap();
        store.reload().await.unwrap();
        let env = store.get();
        let html = render_template(
            &env,
            "home.html",
            &serde_json::json!({ "site_name": "S", "posts": [] }),
        )
        .unwrap();
        assert!(html.contains("No hay publicaciones todavía."), "{html}");
    }

    #[test]
    fn custom_template_name_validation_matches_spec_regex() {
        for valid in [
            "landing.html",
            "a.html",
            "mi-landing_2.html",
            "post2026.html",
            "a-b_c-d.html",
        ] {
            assert!(is_valid_custom_template_name(valid), "{valid}");
        }
        // Frontera de longitud: 80 chars exactos vale, 81 no.
        let at_max = format!("{}.html", "a".repeat(75));
        assert_eq!(at_max.len(), 80);
        assert!(is_valid_custom_template_name(&at_max));
        let over_max = format!("{}.html", "a".repeat(76));
        assert_eq!(over_max.len(), 81);
        assert!(!is_valid_custom_template_name(&over_max));

        for invalid in [
            "../x.html",
            "Landing.html",
            "LANDING.HTML",
            "bad name.html",
            "-x.html",
            "x-.html",
            "x--y.html",
            "x__y.html",
            "x..html",
            "noext",
            "x.htm",
            ".html",
            "",
            "a/b.html",
            "a\\b.html",
            "ñandú.html",
        ] {
            assert!(!is_valid_custom_template_name(invalid), "{invalid:?}");
        }
    }

    #[tokio::test]
    async fn valid_custom_template_loads_without_restart() {
        let (db, _dir) = migrated_db().await;
        let store = TemplateStore::new(&db).await.unwrap();

        let version_id = sqlx::query(
            "INSERT INTO template_versions (template_name, version, source) \
             VALUES ('landing.html', 1, 'LANDING {{ site_name }}')",
        )
        .execute(&db.write_pool)
        .await
        .unwrap()
        .last_insert_rowid();
        sqlx::query("INSERT INTO templates (name, current_version_id) VALUES ('landing.html', ?)")
            .bind(version_id)
            .execute(&db.write_pool)
            .await
            .unwrap();
        store.reload().await.unwrap();

        let env = store.get();
        let html = render_template(
            &env,
            "landing.html",
            &serde_json::json!({ "site_name": "MiSitio" }),
        )
        .unwrap();
        assert!(html.contains("LANDING MiSitio"), "{html}");
        assert!(store.is_selectable("landing.html").await.unwrap());
        assert!(store.is_selectable("detail.html").await.unwrap());
        assert!(!store.is_selectable("home.html").await.unwrap());
        assert!(!store.is_selectable("ghost.html").await.unwrap());
        // #116: ad-hoc seleccionable también como plantilla de serie.
        assert!(store.is_selectable_series("landing.html").await.unwrap());
        assert!(store.is_selectable_series("series.html").await.unwrap());
        assert!(!store.is_selectable_series("podcast.html").await.unwrap());
        assert!(!store.is_selectable_series("episode.html").await.unwrap());
        assert!(
            crate::content::templates::exists_custom_template(&db.read_pool, "landing.html")
                .await
                .unwrap()
        );
        assert!(
            !crate::content::templates::exists_custom_template(&db.read_pool, "ghost.html")
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn corrupt_custom_template_is_discarded_without_startup_error() {
        let (db, _dir) = migrated_db().await;
        let version_id = sqlx::query(
            "INSERT INTO template_versions (template_name, version, source) \
             VALUES ('rotten.html', 1, '{{')",
        )
        .execute(&db.write_pool)
        .await
        .unwrap()
        .last_insert_rowid();
        sqlx::query("INSERT INTO templates (name, current_version_id) VALUES ('rotten.html', ?)")
            .bind(version_id)
            .execute(&db.write_pool)
            .await
            .unwrap();

        // El arranque NO debe fallar y la corrupta queda fuera del entorno.
        let store = TemplateStore::new(&db).await.unwrap();
        let env = store.get();
        assert!(env.get_template("rotten.html").is_err());
        assert!(env.get_template("home.html").is_ok());
    }

    #[test]
    fn effective_sources_fixpoints_dependent_templates() {
        // `landing.html` extiende `layout.html` pero va antes en orden
        // alfabético: el fixpoint multipasada lo acepta igual que si fueran
        // en el otro orden. La corrupta sigue fuera (warn en el punto fijo).
        let overrides = vec![
            (
                "landing.html".to_string(),
                "{% extends \"layout.html\" %}{% block content %}L{% endblock %}".to_string(),
            ),
            (
                "layout.html".to_string(),
                "LAYOUT[{% block content %}{% endblock %}]".to_string(),
            ),
            ("rotten.html".to_string(), "{{".to_string()),
        ];
        let accepted = effective_sources(&overrides);
        assert!(accepted.contains_key("layout.html"), "{accepted:?}");
        assert!(accepted.contains_key("landing.html"), "{accepted:?}");
        assert!(!accepted.contains_key("rotten.html"), "{accepted:?}");

        // Y el entorno construido con ambas renderiza la cadena completa.
        let env = build_effective_environment(&overrides).expect("env");
        let html = render_template(&env, "landing.html", &serde_json::json!({})).unwrap();
        assert!(html.contains("LAYOUT[L"), "{html}");
    }
}
