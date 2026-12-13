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

/// Plantillas de detalle seleccionables como override por post
/// (`posts.template_name`). Subconjunto cerrado de la allowlist: excluye
/// `base.html`, `home.html`, `search.html`, `taxonomy.html` y `404.html`,
/// que no son render de detalle de un post.
pub const SELECTABLE_DETAIL_TEMPLATES: &[&str] = &[
    "detail.html",
    "podcast.html",
    "software.html",
    "tutorial.html",
    "chapter.html",
];

/// ¿Es `name` una plantilla de detalle seleccionable como `template_name`?
pub fn is_selectable_template(name: &str) -> bool {
    SELECTABLE_DETAIL_TEMPLATES.contains(&name)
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
/// incremental: cada override se prueba con los ya aceptados; el que
/// rompe el entorno candidato se descarta (fallback embebido).
fn effective_sources(overrides: &[(String, String)]) -> HashMap<String, String> {
    let mut accepted: HashMap<String, String> = HashMap::new();
    let mut ordered: Vec<&(String, String)> = overrides
        .iter()
        .filter(|(name, _)| is_allowlisted(name))
        .collect();
    ordered.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, source) in ordered {
        let mut candidate = embedded_sources();
        for (n, s) in &accepted {
            candidate.insert(n.clone(), s.clone());
        }
        candidate.insert(name.clone(), source.clone());
        match build_env_from_sources(&candidate) {
            Ok(_) => {
                accepted.insert(name.clone(), source.clone());
            }
            Err(e) => {
                warn!(template = %name, error = %e, "override de plantilla inválido en BD; se usa el embebido");
            }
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
    fn allowlist_is_exactly_the_ten_embedded_templates() {
        let names = embedded_template_names();
        assert_eq!(names.len(), 10, "allowlist: {names:?}");
        for expected in [
            "404.html",
            "base.html",
            "chapter.html",
            "detail.html",
            "home.html",
            "podcast.html",
            "search.html",
            "software.html",
            "taxonomy.html",
            "tutorial.html",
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
            &[
                "detail.html",
                "podcast.html",
                "software.html",
                "tutorial.html",
                "chapter.html",
            ]
        );
        for name in SELECTABLE_DETAIL_TEMPLATES {
            assert!(is_selectable_template(name), "{name}");
            assert!(is_allowlisted(name), "{name}");
        }
        // No son render de detalle: nunca seleccionables como template_name.
        for excluded in [
            "base.html",
            "home.html",
            "search.html",
            "taxonomy.html",
            "404.html",
            "evil.html",
            "../base.html",
            "",
        ] {
            assert!(!is_selectable_template(excluded), "{excluded}");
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
}
