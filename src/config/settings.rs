//! Configuración dinámica en caliente (runtime) con recarga atómica vía ArcSwap.
//!
//! Esta módulo gestiona la tabla `settings` de SQLite y expone una configuración
//! tipada (`RuntimeConfig`) que se actualiza atómicamente sin reiniciar el proceso.

use arc_swap::ArcSwap;
use serde::{Deserialize, Serialize};
use sqlx::{Row, Sqlite, Transaction};
use std::collections::HashMap;
use std::sync::Arc;
use tracing::warn;

use crate::db::{Database, ReadPool, WritePool};
use crate::error::AppResult;

/// Constante única para la máscara de secretos (12 bullets Unicode U+2022).
/// Comparación por IGUALDAD EXACTA — nunca usar heurísticas de "solo bullets".
pub const MASKED_SECRET: &str = "••••••••••••";

/// Verifica si un valor es EXACTAMENTE la máscara de secreto.
fn is_masked_value_exact(value: &str) -> bool {
    value == MASKED_SECRET
}

/// Configuración de runtime tipada, agrupada por categorías.
/// Todos los campos tienen valores por defecto sensatos.
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct RuntimeConfig {
    /// Configuración general del sitio
    pub general: GeneralSettings,
    /// Configuración de autenticación (OIDC/Pocket ID)
    pub auth: AuthSettings,
    /// Configuración MCP
    pub mcp: McpSettings,
    /// Configuración Matrix
    pub matrix: MatrixSettings,
    /// Configuración Valet
    pub valet: ValetSettings,
    /// Configuración Mastodon
    pub mastodon: MastodonSettings,
    /// Configuración OpenGist
    pub opengist: OpenGistSettings,
    /// Configuración Umami Analytics
    pub umami: UmamiSettings,
    /// Configuración SEO global
    pub seo: SeoSettings,
    /// Configuración de correo vía API apimail
    pub mail: MailSettings,
    /// Configuración de medios (subidas)
    pub media: MediaSettings,
    /// Configuración de página de contacto
    pub contact: ContactSettings,
}

// Debug manual para NO filtrar secretos en logs/traces
impl std::fmt::Debug for RuntimeConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RuntimeConfig")
            .field("general", &self.general)
            .field("auth", &self.auth)
            .field("mcp", &self.mcp)
            .field("matrix", &self.matrix)
            .field("valet", &self.valet)
            .field("mastodon", &self.mastodon)
            .field("opengist", &self.opengist)
            .field("umami", &self.umami)
            .field("seo", &self.seo)
            .field("mail", &self.mail)
            .field("media", &self.media)
            .finish()
    }
}

impl RuntimeConfig {
    /// Crea una configuración con todos los valores por defecto.
    #[allow(dead_code)]
    pub fn new() -> Self {
        Self::default()
    }
}

/// Configuración general del sitio
#[derive(Clone, Serialize, Deserialize)]
pub struct GeneralSettings {
    pub site_title: String,
    pub site_description: String,
    pub site_url: String,
    pub author_name: String,
    pub language: String,
    pub timezone: String,
    pub posts_per_page: u32,
    pub log_level: String,
    pub static_dir: String,
    pub media_dir: String,
}

impl Default for GeneralSettings {
    fn default() -> Self {
        Self {
            site_title: "Mi sitio Skribo".to_string(),
            site_description: "CMS monousuario en Rust".to_string(),
            site_url: "http://localhost:8080".to_string(),
            author_name: "".to_string(),
            language: "es".to_string(),
            timezone: "UTC".to_string(),
            posts_per_page: 10,
            log_level: "info".to_string(),
            static_dir: "static".to_string(),
            media_dir: "media".to_string(),
        }
    }
}

impl std::fmt::Debug for GeneralSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GeneralSettings")
            .field("site_title", &self.site_title)
            .field("site_description", &self.site_description)
            .field("site_url", &self.site_url)
            .field("author_name", &self.author_name)
            .field("language", &self.language)
            .field("timezone", &self.timezone)
            .field("posts_per_page", &self.posts_per_page)
            .field("log_level", &self.log_level)
            .finish()
    }
}

/// Configuración de autenticación OIDC (Pocket ID)
#[derive(Clone, Serialize, Deserialize)]
pub struct AuthSettings {
    pub oidc_issuer: String,
    pub oidc_client_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub oidc_client_secret: Option<String>,
    pub oidc_redirect_uri: String,
    pub admin_email: String,
    pub session_secret: String,
    pub setup_completed: bool,
}

impl Default for AuthSettings {
    fn default() -> Self {
        Self {
            oidc_issuer: "".to_string(),
            oidc_client_id: "".to_string(),
            oidc_client_secret: None,
            oidc_redirect_uri: "".to_string(),
            admin_email: "".to_string(),
            session_secret: "".to_string(),
            setup_completed: false,
        }
    }
}

impl std::fmt::Debug for AuthSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthSettings")
            .field("oidc_issuer", &self.oidc_issuer)
            .field("oidc_client_id", &self.oidc_client_id)
            .field("oidc_client_secret", &"<REDACTED>")
            .field("oidc_redirect_uri", &self.oidc_redirect_uri)
            .field("admin_email", &self.admin_email)
            .field("session_secret", &"<REDACTED>")
            .field("setup_completed", &self.setup_completed)
            .finish()
    }
}

/// Estado de auth leído **en vivo** de la tabla `settings` (sin pasar por el
/// `ArcSwap` cacheado). Lo usan solo las rutas protegidas admin para que un
/// `skribo reset-auth` ejecutado en otro proceso surta efecto en el siguiente
/// acceso, sin reiniciar el server. Las rutas públicas siguen usando la caché.
#[derive(Clone, PartialEq, Eq)]
pub struct LiveAuthState {
    /// `auth.setup_completed` en BD (`false` si la clave no existe).
    pub setup_completed: bool,
    /// `auth.session_secret` en BD (vacío si la clave no existe).
    pub session_secret: String,
    /// `auth.admin_email` en BD (vacío si la clave no existe).
    pub admin_email: String,
}

impl std::fmt::Debug for LiveAuthState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveAuthState")
            .field("setup_completed", &self.setup_completed)
            .field("session_secret", &"<REDACTED>")
            .field("admin_email", &self.admin_email)
            .finish()
    }
}

/// Configuración MCP
#[derive(Clone, Serialize, Deserialize)]
pub struct McpSettings {
    pub enabled: bool,
    pub transport: String, // "http" | "stdio"
    pub http_path: String,
    pub bearer_token: String,
}

impl Default for McpSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            transport: "http".to_string(),
            http_path: "/mcp".to_string(),
            bearer_token: "".to_string(),
        }
    }
}

impl std::fmt::Debug for McpSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("McpSettings")
            .field("enabled", &self.enabled)
            .field("transport", &self.transport)
            .field("http_path", &self.http_path)
            .field("bearer_token", &"<REDACTED>")
            .finish()
    }
}

/// Configuración de medios (subidas)
#[derive(Clone, Serialize, Deserialize)]
pub struct MediaSettings {
    pub max_size_mb: i64,
    pub allowed_mime_types: String,
    pub thumbnail_widths: String,
}

impl Default for MediaSettings {
    fn default() -> Self {
        Self {
            max_size_mb: 25,
            allowed_mime_types:
                "image/jpeg,image/png,image/webp,image/gif,image/avif,audio/mpeg,audio/ogg,application/pdf"
                    .to_string(),
            thumbnail_widths: "320,768,1280".to_string(),
        }
    }
}

impl std::fmt::Debug for MediaSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaSettings")
            .field("max_size_mb", &self.max_size_mb)
            .field("allowed_mime_types", &self.allowed_mime_types)
            .field("thumbnail_widths", &self.thumbnail_widths)
            .finish()
    }
}

/// Configuración de página de contacto
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct ContactSettings {
    pub webhook_url: Option<String>,
    pub email_to: Option<String>,
    pub smtp_host: Option<String>,
    pub smtp_port: Option<u16>,
    pub smtp_user: Option<String>,
    pub smtp_pass: Option<String>, // Secret, never logged
    pub smtp_from: Option<String>,
}

impl std::fmt::Debug for ContactSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ContactSettings")
            .field("webhook_url", &self.webhook_url)
            .field("email_to", &self.email_to)
            .field("smtp_host", &self.smtp_host)
            .field("smtp_port", &self.smtp_port)
            .field("smtp_user", &self.smtp_user)
            .field("smtp_pass", &"<REDACTED>")
            .field("smtp_from", &self.smtp_from)
            .finish()
    }
}

/// Configuración Matrix
#[derive(Clone, Serialize, Deserialize)]
pub struct MatrixSettings {
    pub enabled: bool,
    pub homeserver: String,
    pub room_id: String,
    pub access_token: String,
}

impl Default for MatrixSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            homeserver: "".to_string(),
            room_id: "".to_string(),
            access_token: "".to_string(),
        }
    }
}

impl std::fmt::Debug for MatrixSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MatrixSettings")
            .field("enabled", &self.enabled)
            .field("homeserver", &self.homeserver)
            .field("room_id", &self.room_id)
            .field("access_token", &"<REDACTED>")
            .finish()
    }
}

/// Configuración Valet
#[derive(Clone, Serialize, Deserialize)]
pub struct ValetSettings {
    pub enabled: bool,
    pub endpoint: String,
    pub api_key: String,
}

impl Default for ValetSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            endpoint: "".to_string(),
            api_key: "".to_string(),
        }
    }
}

impl std::fmt::Debug for ValetSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ValetSettings")
            .field("enabled", &self.enabled)
            .field("endpoint", &self.endpoint)
            .field("api_key", &"<REDACTED>")
            .finish()
    }
}

/// Configuración Mastodon
#[derive(Clone, Serialize, Deserialize)]
pub struct MastodonSettings {
    pub enabled: bool,
    pub instance_url: String,
    pub client_id: String,
    pub client_secret: String,
    pub access_token: String,
}

impl Default for MastodonSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            instance_url: "".to_string(),
            client_id: "".to_string(),
            client_secret: "".to_string(),
            access_token: "".to_string(),
        }
    }
}

impl std::fmt::Debug for MastodonSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MastodonSettings")
            .field("enabled", &self.enabled)
            .field("instance_url", &self.instance_url)
            .field("client_id", &self.client_id)
            .field("client_secret", &"<REDACTED>")
            .field("access_token", &"<REDACTED>")
            .finish()
    }
}

/// Configuración OpenGist
#[derive(Clone, Serialize, Deserialize)]
pub struct OpenGistSettings {
    pub enabled: bool,
    pub instance_url: String,
    pub api_token: String,
}

impl Default for OpenGistSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            instance_url: "".to_string(),
            api_token: "".to_string(),
        }
    }
}

impl std::fmt::Debug for OpenGistSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenGistSettings")
            .field("enabled", &self.enabled)
            .field("instance_url", &self.instance_url)
            .field("api_token", &"<REDACTED>")
            .finish()
    }
}

/// Configuración Umami Analytics
#[derive(Clone, Serialize, Deserialize)]
pub struct UmamiSettings {
    pub enabled: bool,
    pub script_url: String,
    pub website_id: String,
}

impl Default for UmamiSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            script_url: "".to_string(),
            website_id: "".to_string(),
        }
    }
}

impl std::fmt::Debug for UmamiSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UmamiSettings")
            .field("enabled", &self.enabled)
            .field("script_url", &self.script_url)
            .field("website_id", &self.website_id)
            .finish()
    }
}

/// Configuración SEO global (sin secretos). Valores vacíos = usar comportamiento por defecto.
#[derive(Clone, Serialize, Deserialize)]
pub struct SeoSettings {
    pub robots_txt: String,
    pub google_site_verification: String,
    pub bing_site_verification: String,
    pub title_template: String,
}

impl Default for SeoSettings {
    fn default() -> Self {
        Self {
            robots_txt: String::new(),
            google_site_verification: String::new(),
            bing_site_verification: String::new(),
            title_template: "{page_title} - {site_name}".to_string(),
        }
    }
}

impl std::fmt::Debug for SeoSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SeoSettings")
            .field("robots_txt", &self.robots_txt)
            .field("google_site_verification", &self.google_site_verification)
            .field("bing_site_verification", &self.bing_site_verification)
            .field("title_template", &self.title_template)
            .finish()
    }
}

/// Configuración de correo vía API apimail (sin SMTP directo).
#[derive(Clone, Serialize, Deserialize)]
pub struct MailSettings {
    pub enabled: bool,
    pub api_url: String,
    pub api_key: String,
    pub from_email: String,
    pub from_name: String,
}

impl Default for MailSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            api_url: "".to_string(),
            api_key: "".to_string(),
            from_email: "".to_string(),
            from_name: "".to_string(),
        }
    }
}

impl std::fmt::Debug for MailSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MailSettings")
            .field("enabled", &self.enabled)
            .field("api_url", &self.api_url)
            .field("api_key", &"<REDACTED>")
            .field("from_email", &self.from_email)
            .field("from_name", &self.from_name)
            .finish()
    }
}

/// Almacén de settings con recarga atómica.
#[derive(Clone)]
pub struct SettingsStore {
    /// Configuración actual accesible atómicamente
    config: Arc<ArcSwap<RuntimeConfig>>,
    /// Pool de lectura para consultar settings
    pub read_pool: ReadPool,
    /// Pool de escritura para persistir settings
    pub write_pool: WritePool,
}

impl SettingsStore {
    /// Crea un nuevo SettingsStore y carga la configuración inicial desde la BD.
    pub async fn new(db: &Database) -> AppResult<Self> {
        let store = Self {
            config: Arc::new(ArcSwap::from_pointee(RuntimeConfig::default())),
            read_pool: db.read_pool.clone(),
            write_pool: db.write_pool.clone(),
        };
        store.load().await?;
        Ok(store)
    }

    /// Carga la configuración desde la tabla `settings` y la almacena en ArcSwap.
    /// Si la BD está vacía, usa los valores por defecto.
    pub async fn load(&self) -> AppResult<()> {
        let rows = sqlx::query("SELECT key, value, is_secret, category FROM settings")
            .fetch_all(&self.read_pool)
            .await?;

        let mut config = RuntimeConfig::default();
        let mut settings_map: HashMap<String, (String, bool, String)> = HashMap::new();

        for row in rows {
            let key: String = row.get("key");
            let value: String = row.get("value");
            let is_secret: i64 = row.get("is_secret");
            let category: String = row.get("category");
            settings_map.insert(key, (value, is_secret != 0, category));
        }

        // Poblar config desde settings_map
        Self::populate_config(&mut config, &settings_map);

        self.config.store(Arc::new(config));
        Ok(())
    }

    /// Recarga atómicamente la configuración desde la BD.
    pub async fn reload(&self) -> AppResult<()> {
        self.load().await
    }

    /// Obtiene una referencia a la configuración actual (lectura atómica).
    pub fn get(&self) -> Arc<RuntimeConfig> {
        self.config.load_full()
    }

    /// Lee el estado de auth **directamente de la BD** (`read_pool`), sin usar
    /// el `ArcSwap` cacheado.
    ///
    /// Decisión de diseño: una consulta puntual por request **solo en rutas
    /// admin protegidas** (bajo volumen); sin TTL de caché para cumplir el
    /// "siguiente acceso" del requirement de `reset-auth` en caliente. Esto
    /// hace que un `skribo reset-auth` (otro proceso, solo BD) reactive el
    /// wizard y revoque sesiones sin reiniciar el server. Las rutas públicas
    /// no usan este método y siguen en `ArcSwap`.
    ///
    /// Política fail-closed: los callers de autenticación NO deben caer a la
    /// caché ante error; un fallo de lectura se propaga como error para que el
    /// middleware deniegue acceso en vez de validar contra estado obsoleto.
    pub async fn live_auth_state(&self) -> AppResult<LiveAuthState> {
        let rows = sqlx::query("SELECT key, value FROM settings WHERE key IN (?, ?, ?)")
            .bind("auth.setup_completed")
            .bind("auth.session_secret")
            .bind("auth.admin_email")
            .fetch_all(&self.read_pool)
            .await?;

        let mut state = LiveAuthState {
            setup_completed: false,
            session_secret: String::new(),
            admin_email: String::new(),
        };
        for row in rows {
            let key: String = row.try_get("key")?;
            let value: String = row.try_get("value")?;
            match key.as_str() {
                "auth.setup_completed" => match value.parse::<bool>() {
                    Ok(b) => state.setup_completed = b,
                    Err(_) => {
                        warn!(key, value = %value, "Bool inválido en settings, usando false");
                    }
                },
                "auth.session_secret" => state.session_secret = value,
                "auth.admin_email" => state.admin_email = value,
                _ => {}
            }
        }
        Ok(state)
    }

    /// Obtiene un setting individual por clave (lectura desde BD).
    /// Devuelve SettingValue según el contrato: secretos incluyen has_value/masked.
    #[allow(dead_code)]
    pub async fn get_key(&self, key: &str) -> AppResult<Option<SettingValue>> {
        let row = sqlx::query(
            "SELECT key, value, is_secret, category, description FROM settings WHERE key = ?",
        )
        .bind(key)
        .fetch_optional(&self.read_pool)
        .await?;

        Ok(row.map(|r| {
            let key: String = r.get("key");
            let value: String = r.get("value");
            let is_secret: bool = r.get::<i64, _>("is_secret") != 0;
            let category: String = r.get("category");
            let description: Option<String> = r.get("description");

            SettingValue::for_response(key, value, is_secret, category, description)
        }))
    }

    /// Establece un setting (escritura en BD via write_pool).
    /// Si `is_secret` es true y el valor ES EXACTAMENTE la máscara (MASKED_SECRET),
    /// conserva el valor previo. Semántica: máscara = "no tocar este campo".
    #[allow(dead_code)]
    pub async fn set_key(
        &self,
        key: &str,
        value: &str,
        is_secret: bool,
        category: &str,
        description: Option<&str>,
    ) -> AppResult<()> {
        // Si es secreto y el valor ES EXACTAMENTE la máscara, no actualizar el valor real
        let final_value = if is_secret && is_masked_value_exact(value) {
            // Obtener valor actual de la BD (solo para verificar existencia)
            if let Some(_current) = self.get_key(key).await? {
                // current.value es None para secretos (contrato API), pero en BD sí hay valor
                // Necesitamos leer el valor real de la BD
                let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
                    .bind(key)
                    .fetch_optional(&self.read_pool)
                    .await?;
                row.map(|r| r.get::<String, _>("value"))
                    .unwrap_or_else(|| value.to_string())
            } else {
                // No hay valor previo y envían máscara: no insertar la máscara como valor real
                // Devolvemos string vacío para que no se guarde nada (el INSERT usaría '')
                // Pero mejor: no hacer nada y retornar early
                return Ok(());
            }
        } else {
            value.to_string()
        };

        sqlx::query(
            r#"
            INSERT INTO settings (key, value, is_secret, category, description, updated_at)
            VALUES (?, ?, ?, ?, ?, datetime('now'))
            ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                is_secret = excluded.is_secret,
                category = excluded.category,
                description = excluded.description,
                updated_at = datetime('now')
            "#,
        )
        .bind(key)
        .bind(final_value)
        .bind(is_secret as i64)
        .bind(category)
        .bind(description)
        .execute(&self.write_pool)
        .await?;

        // Recargar config atómicamente
        self.reload().await
    }

    /// Establece múltiples settings en UNA sola transacción.
    /// Preserva secretos (máscara = no tocar) DENTRO de la transacción.
    /// Recarga config UNA sola vez tras commit.
    pub async fn set_many(
        &self,
        settings: &[(&str, &str, bool, &str, Option<&str>)],
    ) -> AppResult<()> {
        let mut tx: Transaction<'_, Sqlite> = self.write_pool.begin().await?;

        for (key, value, is_secret, category, description) in settings {
            // Si es secreto y el valor ES EXACTAMENTE la máscara, saltar (no tocar)
            if *is_secret && is_masked_value_exact(value) {
                continue;
            }

            sqlx::query(
                r#"
                INSERT INTO settings (key, value, is_secret, category, description, updated_at)
                VALUES (?, ?, ?, ?, ?, datetime('now'))
                ON CONFLICT(key) DO UPDATE SET
                    value = excluded.value,
                    is_secret = excluded.is_secret,
                    category = excluded.category,
                    description = excluded.description,
                    updated_at = datetime('now')
                "#,
            )
            .bind(key)
            .bind(value)
            .bind(*is_secret as i64)
            .bind(category)
            .bind(description)
            .execute(&mut *tx)
            .await?;
        }

        tx.commit().await?;

        // Recargar config UNA sola vez tras commit
        self.reload().await
    }

    /// Elimina múltiples keys en una sola transacción y recarga config.
    pub async fn delete_keys(&self, keys: &[&str]) -> AppResult<()> {
        if keys.is_empty() {
            return Ok(());
        }

        let mut tx: Transaction<'_, Sqlite> = self.write_pool.begin().await?;

        for key in keys {
            sqlx::query("DELETE FROM settings WHERE key = ?")
                .bind(key)
                .execute(&mut *tx)
                .await?;
        }

        tx.commit().await?;

        // Recargar config UNA sola vez tras commit
        self.reload().await
    }

    /// Pobla un RuntimeConfig desde un mapa de settings crudos.
    /// Parseo único con avisos para valores inválidos (sin unwrap_or silencioso).
    fn populate_config(
        config: &mut RuntimeConfig,
        settings: &HashMap<String, (String, bool, String)>,
    ) {
        // Helper para obtener valor raw (None si no existe)
        let get_raw =
            |key: &str| -> Option<String> { settings.get(key).map(|(v, _, _)| v.clone()) };

        let parse_bool_or_default = |key: &str, raw: Option<String>, default: bool| -> bool {
            match raw {
                Some(v) => match v.parse() {
                    Ok(b) => b,
                    Err(_) => {
                        warn!(key, value = %v, default, "Bool inválido en settings, usando default");
                        default
                    }
                },
                None => default,
            }
        };

        let parse_u32_or_default = |key: &str, raw: Option<String>, default: u32| -> u32 {
            match raw {
                Some(v) => match v.parse() {
                    Ok(n) => n,
                    Err(_) => {
                        warn!(key, value = %v, default, "u32 inválido en settings, usando default");
                        default
                    }
                },
                None => default,
            }
        };

        // General
        config.general.site_title =
            get_raw("general.site_title").unwrap_or_else(|| GeneralSettings::default().site_title);
        config.general.site_description = get_raw("general.site_description")
            .unwrap_or_else(|| GeneralSettings::default().site_description);
        config.general.site_url =
            get_raw("general.site_url").unwrap_or_else(|| GeneralSettings::default().site_url);
        config.general.author_name = get_raw("general.author_name")
            .unwrap_or_else(|| GeneralSettings::default().author_name);
        config.general.language =
            get_raw("general.language").unwrap_or_else(|| GeneralSettings::default().language);
        config.general.timezone =
            get_raw("general.timezone").unwrap_or_else(|| GeneralSettings::default().timezone);
        config.general.posts_per_page = parse_u32_or_default(
            "general.posts_per_page",
            get_raw("general.posts_per_page"),
            10,
        );
        config.general.log_level =
            get_raw("general.log_level").unwrap_or_else(|| GeneralSettings::default().log_level);

        // Auth
        config.auth.oidc_issuer =
            get_raw("auth.oidc_issuer").unwrap_or_else(|| AuthSettings::default().oidc_issuer);
        config.auth.oidc_client_id = get_raw("auth.oidc_client_id")
            .unwrap_or_else(|| AuthSettings::default().oidc_client_id);
        config.auth.oidc_client_secret = get_raw("auth.oidc_client_secret");
        config.auth.oidc_redirect_uri = get_raw("auth.oidc_redirect_uri")
            .unwrap_or_else(|| AuthSettings::default().oidc_redirect_uri);
        config.auth.admin_email =
            get_raw("auth.admin_email").unwrap_or_else(|| AuthSettings::default().admin_email);
        config.auth.session_secret = get_raw("auth.session_secret")
            .unwrap_or_else(|| AuthSettings::default().session_secret);
        config.auth.setup_completed = parse_bool_or_default(
            "auth.setup_completed",
            get_raw("auth.setup_completed"),
            false,
        );

        // MCP
        config.mcp.enabled = parse_bool_or_default("mcp.enabled", get_raw("mcp.enabled"), false);
        config.mcp.transport =
            get_raw("mcp.transport").unwrap_or_else(|| McpSettings::default().transport);
        config.mcp.http_path =
            get_raw("mcp.http_path").unwrap_or_else(|| McpSettings::default().http_path);
        config.mcp.bearer_token =
            get_raw("mcp.bearer_token").unwrap_or_else(|| McpSettings::default().bearer_token);

        // Media
        config.media.max_size_mb = match get_raw("media.max_size_mb") {
            Some(v) => match v.parse::<i64>() {
                Ok(n) if n > 0 => n,
                _ => {
                    warn!(key = "media.max_size_mb", value = %v, default = MediaSettings::default().max_size_mb, "max_size_mb inválido (debe ser > 0) en settings, usando default");
                    MediaSettings::default().max_size_mb
                }
            },
            None => MediaSettings::default().max_size_mb,
        };
        config.media.allowed_mime_types = get_raw("media.allowed_mime_types")
            .unwrap_or_else(|| MediaSettings::default().allowed_mime_types);
        config.media.thumbnail_widths = match get_raw("media.thumbnail_widths") {
            Some(v) => match crate::media::parse_thumbnail_widths(&v) {
                Ok(_) => v,
                Err(e) => {
                    warn!(key = "media.thumbnail_widths", value = %v, error = %e, default = MediaSettings::default().thumbnail_widths, "thumbnail_widths inválido en settings, usando default");
                    MediaSettings::default().thumbnail_widths
                }
            },
            None => MediaSettings::default().thumbnail_widths,
        };

        // Matrix
        config.matrix.enabled =
            parse_bool_or_default("matrix.enabled", get_raw("matrix.enabled"), false);
        config.matrix.homeserver =
            get_raw("matrix.homeserver").unwrap_or_else(|| MatrixSettings::default().homeserver);
        config.matrix.room_id =
            get_raw("matrix.room_id").unwrap_or_else(|| MatrixSettings::default().room_id);
        config.matrix.access_token = get_raw("matrix.access_token")
            .unwrap_or_else(|| MatrixSettings::default().access_token);

        // Valet
        config.valet.enabled =
            parse_bool_or_default("valet.enabled", get_raw("valet.enabled"), false);
        config.valet.endpoint =
            get_raw("valet.endpoint").unwrap_or_else(|| ValetSettings::default().endpoint);
        config.valet.api_key =
            get_raw("valet.api_key").unwrap_or_else(|| ValetSettings::default().api_key);

        // Mastodon
        config.mastodon.enabled =
            parse_bool_or_default("mastodon.enabled", get_raw("mastodon.enabled"), false);
        config.mastodon.instance_url = get_raw("mastodon.instance_url")
            .unwrap_or_else(|| MastodonSettings::default().instance_url);
        config.mastodon.client_id =
            get_raw("mastodon.client_id").unwrap_or_else(|| MastodonSettings::default().client_id);
        config.mastodon.client_secret = get_raw("mastodon.client_secret")
            .unwrap_or_else(|| MastodonSettings::default().client_secret);
        config.mastodon.access_token = get_raw("mastodon.access_token")
            .unwrap_or_else(|| MastodonSettings::default().access_token);

        // OpenGist
        config.opengist.enabled =
            parse_bool_or_default("opengist.enabled", get_raw("opengist.enabled"), false);
        config.opengist.instance_url = get_raw("opengist.instance_url")
            .unwrap_or_else(|| OpenGistSettings::default().instance_url);
        config.opengist.api_token =
            get_raw("opengist.api_token").unwrap_or_else(|| OpenGistSettings::default().api_token);

        // Umami
        config.umami.enabled =
            parse_bool_or_default("umami.enabled", get_raw("umami.enabled"), false);
        config.umami.script_url =
            get_raw("umami.script_url").unwrap_or_else(|| UmamiSettings::default().script_url);
        config.umami.website_id =
            get_raw("umami.website_id").unwrap_or_else(|| UmamiSettings::default().website_id);

        // SEO global
        config.seo.robots_txt =
            get_raw("seo.robots_txt").unwrap_or_else(|| SeoSettings::default().robots_txt);
        config.seo.google_site_verification = get_raw("seo.google_site_verification")
            .unwrap_or_else(|| SeoSettings::default().google_site_verification);
        config.seo.bing_site_verification = get_raw("seo.bing_site_verification")
            .unwrap_or_else(|| SeoSettings::default().bing_site_verification);
        config.seo.title_template =
            get_raw("seo.title_template").unwrap_or_else(|| SeoSettings::default().title_template);

        // Correo (apimail)
        config.mail.enabled = parse_bool_or_default("mail.enabled", get_raw("mail.enabled"), false);
        config.mail.api_url =
            get_raw("mail.api_url").unwrap_or_else(|| MailSettings::default().api_url);
        config.mail.api_key =
            get_raw("mail.api_key").unwrap_or_else(|| MailSettings::default().api_key);
        config.mail.from_email =
            get_raw("mail.from_email").unwrap_or_else(|| MailSettings::default().from_email);
        config.mail.from_name =
            get_raw("mail.from_name").unwrap_or_else(|| MailSettings::default().from_name);

        // Contacto
        config.contact.webhook_url = get_raw("contact_webhook_url");
        config.contact.email_to = get_raw("contact_email_to");
        config.contact.smtp_host = get_raw("smtp_host");
        config.contact.smtp_port = get_raw("smtp_port").and_then(|s| s.parse::<u16>().ok());
        config.contact.smtp_user = get_raw("smtp_user");
        config.contact.smtp_pass = get_raw("smtp_pass");
        config.contact.smtp_from = get_raw("smtp_from");
    }
}

/// Valor de setting devuelto por la API (con secreto enmascarado).
/// Contrato:
/// - Secretos SIN valor en BD: `{"has_value":false,"masked":null}` (no incluye `value`)
/// - Secretos CON valor en BD: `{"has_value":true,"masked":"••••••••••••"}` (no incluye `value`)
/// - No secretos: incluye `value` con el valor real, `has_value`/`masked` no aplican
#[derive(Clone, Serialize, Deserialize)]
pub struct SettingValue {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    pub is_secret: bool,
    pub category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Solo para secretos: true si hay valor real en BD
    #[serde(skip_serializing_if = "Option::is_none")]
    pub has_value: Option<bool>,
    /// Solo para secretos con valor: la máscara fija de 12 bullets
    #[serde(skip_serializing_if = "Option::is_none")]
    pub masked: Option<String>,
}

// Implementación manual de Debug para NO filtrar secretos en logs/traces
impl std::fmt::Debug for SettingValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut ds = f.debug_struct("SettingValue");
        ds.field("key", &self.key);
        ds.field("is_secret", &self.is_secret);
        ds.field("category", &self.category);
        ds.field("description", &self.description);
        if self.is_secret {
            ds.field("value", &"<REDACTED>");
            ds.field("has_value", &self.has_value);
            ds.field("masked", &self.masked);
        } else {
            ds.field("value", &self.value);
        }
        ds.finish()
    }
}

impl SettingValue {
    /// Crea un SettingValue para respuesta API según el contrato de máscara.
    pub fn for_response(
        key: String,
        value: String,
        is_secret: bool,
        category: String,
        description: Option<String>,
    ) -> Self {
        if is_secret {
            if value.is_empty() {
                // Secreto SIN valor en BD
                Self {
                    key,
                    value: None,
                    is_secret: true,
                    category,
                    description,
                    has_value: Some(false),
                    masked: None,
                }
            } else {
                // Secreto CON valor en BD
                Self {
                    key,
                    value: None,
                    is_secret: true,
                    category,
                    description,
                    has_value: Some(true),
                    masked: Some(MASKED_SECRET.to_string()),
                }
            }
        } else {
            // No secreto: devuelve valor real
            Self {
                key,
                value: Some(value),
                is_secret: false,
                category,
                description,
                has_value: None,
                masked: None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;
    use std::sync::Arc;
    use tempfile::TempDir;

    struct TestDb {
        _dir: Arc<TempDir>,
        db: Database,
    }

    async fn create_test_db() -> TestDb {
        let dir = Arc::new(tempfile::tempdir().unwrap());
        let db_path = dir.path().join("test.db");
        let db = Database::new(&db_path).await.unwrap();
        TestDb { _dir: dir, db }
    }

    #[tokio::test]
    async fn test_settings_store_load_defaults_empty_db() {
        let test_db = create_test_db().await;
        test_db.db.migrate().await.unwrap();

        let store = SettingsStore::new(&test_db.db).await.unwrap();
        let config = store.get();

        // Verifica valores por defecto
        assert_eq!(config.general.site_title, "Mi sitio Skribo");
        assert_eq!(config.general.log_level, "info");
        assert!(!config.auth.setup_completed);
        assert!(!config.mcp.enabled);
        assert!(!config.matrix.enabled);
        assert!(!config.valet.enabled);
        assert!(!config.mastodon.enabled);
        assert!(!config.opengist.enabled);
        assert!(!config.umami.enabled);
        assert!(!config.mail.enabled);
        // SEO global (issue #60): defaults retrocompatibles
        assert_eq!(config.seo.title_template, "{page_title} - {site_name}");
        assert_eq!(config.seo.robots_txt, "");
        assert_eq!(config.seo.google_site_verification, "");
        assert_eq!(config.seo.bing_site_verification, "");
    }

    #[tokio::test]
    async fn test_seo_settings_reload_reflects_db_change() {
        let test_db = create_test_db().await;
        test_db.db.migrate().await.unwrap();

        let store = SettingsStore::new(&test_db.db).await.unwrap();
        assert_eq!(store.get().seo.title_template, "{page_title} - {site_name}");

        sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
            .bind("seo.title_template")
            .bind("{site_name} | {page_title}")
            .bind(0)
            .bind("seo")
            .execute(&test_db.db.write_pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
            .bind("seo.google_site_verification")
            .bind("googletoken123")
            .bind(0)
            .bind("seo")
            .execute(&test_db.db.write_pool)
            .await
            .unwrap();

        store.reload().await.unwrap();

        assert_eq!(store.get().seo.title_template, "{site_name} | {page_title}");
        assert_eq!(store.get().seo.google_site_verification, "googletoken123");
    }

    #[tokio::test]
    async fn test_settings_store_reload_reflects_db_change() {
        let test_db = create_test_db().await;
        test_db.db.migrate().await.unwrap();

        let store = SettingsStore::new(&test_db.db).await.unwrap();

        // Verifica valor inicial
        assert_eq!(store.get().general.site_title, "Mi sitio Skribo");

        // Inserta un setting en la BD directamente
        sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
            .bind("general.site_title")
            .bind("Nuevo Título")
            .bind(0)
            .bind("general")
            .execute(&test_db.db.write_pool)
            .await
            .unwrap();

        // Recarga
        store.reload().await.unwrap();

        // Verifica que el cambio se refleja
        assert_eq!(store.get().general.site_title, "Nuevo Título");
    }

    #[tokio::test]
    async fn test_live_auth_state_reflects_external_delete_without_reload() {
        let test_db = create_test_db().await;
        test_db.db.migrate().await.unwrap();

        let store = SettingsStore::new(&test_db.db).await.unwrap();
        store
            .set_many(&[
                ("auth.setup_completed", "true", false, "auth", None),
                (
                    "auth.session_secret",
                    "0123456789abcdef0123456789abcdef",
                    true,
                    "auth",
                    None,
                ),
                ("auth.admin_email", "admin@example.com", false, "auth", None),
            ])
            .await
            .unwrap();
        assert!(store.live_auth_state().await.unwrap().setup_completed);

        // Simula `reset-auth` en otro proceso: DELETE directo, sin reload().
        for key in ["auth.setup_completed", "auth.session_secret"] {
            sqlx::query("DELETE FROM settings WHERE key = ?")
                .bind(key)
                .execute(&store.write_pool)
                .await
                .unwrap();
        }

        // La caché ArcSwap sigue obsoleta, pero el estado vivo ya refleja el reset.
        assert!(store.get().auth.setup_completed);
        let live = store.live_auth_state().await.unwrap();
        assert!(!live.setup_completed);
        assert!(live.session_secret.is_empty());
        assert_eq!(live.admin_email, "admin@example.com");
    }

    #[tokio::test]
    async fn test_settings_store_set_key_updates_db_and_reloads() {
        let test_db = create_test_db().await;
        test_db.db.migrate().await.unwrap();

        let store = SettingsStore::new(&test_db.db).await.unwrap();

        // Actualiza un setting no secreto
        store
            .set_key(
                "general.site_title",
                "Título desde API",
                false,
                "general",
                None,
            )
            .await
            .unwrap();

        // Verifica en BD
        let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
            .bind("general.site_title")
            .fetch_one(&test_db.db.read_pool)
            .await
            .unwrap();
        let value: String = row.get("value");
        assert_eq!(value, "Título desde API");

        // Verifica en config recargada
        assert_eq!(store.get().general.site_title, "Título desde API");
    }

    #[tokio::test]
    async fn test_settings_store_set_secret_preserves_value_when_masked() {
        let test_db = create_test_db().await;
        test_db.db.migrate().await.unwrap();

        let store = SettingsStore::new(&test_db.db).await.unwrap();

        // Primero establece un secreto real
        store
            .set_key(
                "auth.session_secret",
                "secreto-real-123",
                true,
                "auth",
                None,
            )
            .await
            .unwrap();

        // Verifica que se guardó
        let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
            .bind("auth.session_secret")
            .fetch_one(&test_db.db.read_pool)
            .await
            .unwrap();
        let value: String = row.get("value");
        assert_eq!(value, "secreto-real-123");

        // Ahora intenta actualizar con la máscara (simula formulario que no toca el campo)
        store
            .set_key("auth.session_secret", "••••••••••••", true, "auth", None)
            .await
            .unwrap();

        // Verifica que el valor real se conservó
        let row = sqlx::query("SELECT value FROM settings WHERE key = ?")
            .bind("auth.session_secret")
            .fetch_one(&test_db.db.read_pool)
            .await
            .unwrap();
        let value: String = row.get("value");
        assert_eq!(value, "secreto-real-123");
    }

    #[tokio::test]
    async fn test_settings_store_get_key_returns_setting_value() {
        let test_db = create_test_db().await;
        test_db.db.migrate().await.unwrap();

        let store = SettingsStore::new(&test_db.db).await.unwrap();

        // Inserta un setting no secreto
        sqlx::query(
            "INSERT INTO settings (key, value, is_secret, category, description) VALUES (?, ?, ?, ?, ?)",
        )
        .bind("general.site_title")
        .bind("Título de prueba")
        .bind(0)
        .bind("general")
        .bind("Título del sitio")
        .execute(&test_db.db.write_pool)
        .await
        .unwrap();

        // Obtiene el setting
        let setting = store.get_key("general.site_title").await.unwrap().unwrap();
        assert_eq!(setting.key, "general.site_title");
        assert_eq!(setting.value, Some("Título de prueba".to_string()));
        assert!(!setting.is_secret);
        assert_eq!(setting.category, "general");
        assert_eq!(setting.description, Some("Título del sitio".to_string()));
        assert!(setting.has_value.is_none());
        assert!(setting.masked.is_none());

        // Inserta un setting secreto CON valor
        sqlx::query(
            "INSERT INTO settings (key, value, is_secret, category, description) VALUES (?, ?, ?, ?, ?)",
        )
        .bind("auth.oidc_client_secret")
        .bind("secreto-en-bd")
        .bind(1)
        .bind("auth")
        .bind("Client secret OIDC")
        .execute(&test_db.db.write_pool)
        .await
        .unwrap();

        let secret_setting = store
            .get_key("auth.oidc_client_secret")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(secret_setting.key, "auth.oidc_client_secret");
        assert!(secret_setting.value.is_none());
        assert!(secret_setting.is_secret);
        assert_eq!(secret_setting.category, "auth");
        assert_eq!(secret_setting.has_value, Some(true));
        assert_eq!(secret_setting.masked, Some(MASKED_SECRET.to_string()));

        // Inserta un setting secreto SIN valor (string vacío)
        sqlx::query("INSERT INTO settings (key, value, is_secret, category) VALUES (?, ?, ?, ?)")
            .bind("mcp.bearer_token")
            .bind("")
            .bind(1)
            .bind("mcp")
            .execute(&test_db.db.write_pool)
            .await
            .unwrap();

        let empty_secret = store.get_key("mcp.bearer_token").await.unwrap().unwrap();
        assert_eq!(empty_secret.key, "mcp.bearer_token");
        assert!(empty_secret.value.is_none());
        assert!(empty_secret.is_secret);
        assert_eq!(empty_secret.has_value, Some(false));
        assert!(empty_secret.masked.is_none());
    }

    #[tokio::test]
    async fn test_setting_value_for_response_masks_secrets() {
        let secret = SettingValue::for_response(
            "auth.oidc_client_secret".to_string(),
            "secreto-real".to_string(),
            true,
            "auth".to_string(),
            None,
        );
        assert!(secret.value.is_none());
        assert!(secret.is_secret);
        assert_eq!(secret.has_value, Some(true));
        assert_eq!(secret.masked, Some(MASKED_SECRET.to_string()));

        let secret_empty = SettingValue::for_response(
            "auth.oidc_client_secret".to_string(),
            "".to_string(),
            true,
            "auth".to_string(),
            None,
        );
        assert!(secret_empty.value.is_none());
        assert!(secret_empty.is_secret);
        assert_eq!(secret_empty.has_value, Some(false));
        assert!(secret_empty.masked.is_none());

        let public = SettingValue::for_response(
            "general.site_title".to_string(),
            "Mi Sitio".to_string(),
            false,
            "general".to_string(),
            None,
        );
        assert_eq!(public.value, Some("Mi Sitio".to_string()));
        assert!(!public.is_secret);
        assert!(public.has_value.is_none());
        assert!(public.masked.is_none());
    }
}
