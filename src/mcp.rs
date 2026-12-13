//! Servidor MCP (Model Context Protocol) de Skribo.
//!
//! Todo el contenido real vive tras la feature Cargo `mcp` (opt-in). Sin ella
//! el módulo compila vacío para que `pub mod mcp;` siga existiendo y el build
//! por defecto no arrastre `rmcp`/`schemars`.

#[cfg(feature = "mcp")]
mod enabled {
    use std::sync::Arc;

    use rmcp::{
        handler::server::{
            router::tool::ToolRouter,
            wrapper::{Json, Parameters},
        },
        model::{Implementation, ServerCapabilities, ServerConfig},
        tool, tool_handler, tool_router,
        transport::streamable_http_server::{
            session::local::LocalSessionManager, StreamableHttpServerConfig, StreamableHttpService,
        },
        ServerHandler,
    };
    use serde::Deserialize;

    use crate::content::{
        self, ListPostsQuery, NewPost, PodcastMeta, PostStatus, PostType, SearchPostsQuery,
        SoftwareMeta, Visibility,
    };
    use crate::error::AppError;
    use crate::web::AppState;

    /// Renderiza un fallo de dominio como error de tool con código estable.
    ///
    /// Los errores de dominio conservan su mensaje (no sensible); los fallos
    /// internos se enmascaran para no filtrar detalles/credenciales.
    fn tool_error(error: &AppError) -> String {
        match error {
            AppError::Validation(msg) => format!("validation: {msg}"),
            AppError::NotFound(msg) => format!("not_found: {msg}"),
            AppError::Conflict(msg) => format!("conflict: {msg}"),
            AppError::Unauthorized(_) => "unauthorized: authentication required".to_string(),
            AppError::Forbidden(_) => "forbidden: access denied".to_string(),
            _ => "internal_error: internal server error".to_string(),
        }
    }

    /// Error de entrada del propio transporte (dialecto inválido).
    fn invalid_input(message: &str) -> String {
        format!("validation: {message}")
    }

    fn parse_post_type(value: Option<String>) -> Result<Option<PostType>, String> {
        match value {
            Some(s) => s
                .parse::<PostType>()
                .map(Some)
                .map_err(|_| invalid_input(&format!("post_type inválido: {s}"))),
            None => Ok(None),
        }
    }

    fn parse_status(value: Option<String>) -> Result<Option<PostStatus>, String> {
        match value {
            Some(s) => s
                .parse::<PostStatus>()
                .map(Some)
                .map_err(|_| invalid_input(&format!("status inválido: {s}"))),
            None => Ok(None),
        }
    }

    fn parse_visibility(value: Option<String>) -> Result<Visibility, String> {
        match value {
            Some(s) => s
                .parse::<Visibility>()
                .map_err(|_| invalid_input(&format!("visibility inválida: {s}"))),
            None => Ok(Visibility::default()),
        }
    }

    fn effective_limit(limit: Option<i64>) -> i64 {
        match limit {
            Some(l) if l > 0 => l,
            _ => 20,
        }
    }

    fn effective_offset(offset: Option<i64>) -> i64 {
        offset.unwrap_or(0).max(0)
    }

    #[derive(Debug, Deserialize, schemars::JsonSchema)]
    pub struct ListPostsInput {
        /// Tipo de post (post, page, tutorial, chapter, podcast, software, note).
        pub post_type: Option<String>,
        /// Estado (draft, published, archived).
        pub status: Option<String>,
        /// Tamaño de página (por defecto 20).
        pub limit: Option<i64>,
        /// Desplazamiento (por defecto 0).
        pub offset: Option<i64>,
    }

    #[derive(Debug, Deserialize, schemars::JsonSchema)]
    pub struct GetPostInput {
        /// Identificador del post.
        pub id: String,
    }

    #[derive(Debug, Deserialize, schemars::JsonSchema)]
    pub struct SearchPostsInput {
        /// Consulta de texto a buscar (requerida).
        pub q: String,
        /// Tipo de post.
        pub post_type: Option<String>,
        /// Estado.
        pub status: Option<String>,
        /// Tamaño de página (por defecto 20).
        pub limit: Option<i64>,
        /// Desplazamiento (por defecto 0).
        pub offset: Option<i64>,
    }

    #[derive(Debug, Deserialize, schemars::JsonSchema)]
    pub struct DeletePostInput {
        /// Identificador del post a eliminar.
        pub id: String,
    }

    #[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
    pub struct PodcastMetaInput {
        pub audio_url: String,
        #[serde(default = "default_audio_type")]
        pub audio_type: String,
        #[serde(default)]
        pub duration_seconds: i64,
        #[serde(default)]
        pub episode_number: Option<i64>,
        #[serde(default)]
        pub season_number: Option<i64>,
        #[serde(default)]
        pub episode_type: Option<String>,
        #[serde(default)]
        pub explicit: bool,
        #[serde(default)]
        pub guid: Option<String>,
    }

    fn default_audio_type() -> String {
        "audio/mpeg".to_string()
    }

    impl From<PodcastMetaInput> for PodcastMeta {
        fn from(value: PodcastMetaInput) -> Self {
            Self {
                audio_url: value.audio_url,
                audio_type: value.audio_type,
                duration_seconds: value.duration_seconds,
                episode_number: value.episode_number,
                season_number: value.season_number,
                episode_type: value.episode_type,
                explicit: value.explicit,
                guid: value.guid,
            }
        }
    }

    #[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
    pub struct SoftwareMetaInput {
        pub version: String,
        #[serde(default)]
        pub license: Option<String>,
        #[serde(default)]
        pub repository_url: Option<String>,
        #[serde(default)]
        pub download_url: Option<String>,
        #[serde(default)]
        pub changelog_md: Option<String>,
        #[serde(default)]
        pub requirements_md: Option<String>,
        #[serde(default)]
        pub platform: Option<String>,
        #[serde(default)]
        pub architecture: Option<String>,
    }

    impl From<SoftwareMetaInput> for SoftwareMeta {
        fn from(value: SoftwareMetaInput) -> Self {
            Self {
                version: value.version,
                license: value.license,
                repository_url: value.repository_url,
                download_url: value.download_url,
                changelog_md: value.changelog_md,
                requirements_md: value.requirements_md,
                platform: value.platform,
                architecture: value.architecture,
            }
        }
    }

    /// Entrada de creación de post (mapea a [`NewPost`]).
    #[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
    pub struct NewPostInput {
        pub slug: String,
        /// Tipo de post (post, page, tutorial, chapter, podcast, software, note).
        pub post_type: String,
        pub title: String,
        #[serde(default)]
        pub summary: Option<String>,
        #[serde(default)]
        pub content_md: String,
        /// Estado (draft, published, archived). Por defecto `draft`.
        #[serde(default)]
        pub status: Option<String>,
        /// Visibilidad (public, private, password). Por defecto `public`.
        #[serde(default)]
        pub visibility: Option<String>,
        #[serde(default)]
        pub tutorial_id: Option<String>,
        #[serde(default)]
        pub chapter_order: i64,
        #[serde(default)]
        pub password_hash: Option<String>,
        /// Plantilla de detalle seleccionable (detail/podcast/software/
        /// tutorial/chapter.html o una ad-hoc existente). Solo se admite en post/page/note.
        /// Vacío o ausente = sin override (NULL).
        #[serde(default)]
        pub template_name: Option<String>,
        #[serde(default)]
        pub podcast: Option<PodcastMetaInput>,
        #[serde(default)]
        pub software: Option<SoftwareMetaInput>,
        #[serde(default)]
        pub term_slugs: Vec<String>,
    }

    impl NewPostInput {
        async fn into_new_post(self, state: &AppState) -> Result<NewPost, String> {
            let post_type = self
                .post_type
                .parse::<PostType>()
                .map_err(|_| invalid_input(&format!("post_type inválido: {}", self.post_type)))?;
            let status = match self.status {
                Some(s) => s
                    .parse::<PostStatus>()
                    .map_err(|_| invalid_input(&format!("status inválido: {s}")))?,
                None => PostStatus::default(),
            };
            let visibility = parse_visibility(self.visibility)?;

            // Misma validación que la API admin: detalle embebido o ad-hoc
            // existente en BD, y tipos admitidos (post/page/note). Se rechaza
            // ANTES de delegar a content para no abrir bypass por transporte MCP.
            if let Some(name) = self.template_name.as_deref() {
                if !name.trim().is_empty() {
                    let selectable = state
                        .templates
                        .is_selectable(name)
                        .await
                        .map_err(|e| tool_error(&e))?;
                    if !selectable {
                        return Err(invalid_input(&format!(
                            "template_name no es una plantilla de detalle seleccionable: {name}"
                        )));
                    }
                    if !matches!(post_type, PostType::Post | PostType::Page | PostType::Note) {
                        return Err(invalid_input(&format!(
                            "template_name solo se admite en posts de tipo post/page/note \
                             (post_type actual: {})",
                            post_type.as_str()
                        )));
                    }
                }
            }

            Ok(NewPost {
                featured_media_id: None,
                slug: self.slug,
                post_type,
                title: self.title,
                summary: self.summary,
                content_md: self.content_md,
                status,
                visibility,
                tutorial_id: self.tutorial_id,
                chapter_order: self.chapter_order,
                password_hash: self.password_hash,
                external_id: None,
                meta_title: None,
                meta_description: None,
                canonical_url: None,
                og_title: None,
                og_description: None,
                og_image_id: None,
                robots_noindex: 0,
                focus_keyword: None,
                template_name: self.template_name,
                podcast: self.podcast.map(Into::into),
                software: self.software.map(Into::into),
                term_slugs: self.term_slugs,
            })
        }
    }

    /// Entrada de actualización: id + campos del post.
    #[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
    pub struct UpdatePostInput {
        /// Identificador del post a actualizar.
        pub id: String,
        #[serde(flatten)]
        pub post: NewPostInput,
    }

    /// Servidor MCP de Skribo: delega en la capa `content` sobre el estado
    /// compartido (mismo servicio que el admin), sin reimplementar lógica.
    #[derive(Clone)]
    pub struct SkriboMcp {
        state: Arc<AppState>,
        tool_router: ToolRouter<Self>,
    }

    #[tool_router]
    impl SkriboMcp {
        /// Construye el servidor MCP sobre el estado compartido de la app.
        pub fn new(state: Arc<AppState>) -> Self {
            Self {
                state,
                tool_router: Self::tool_router(),
            }
        }

        /// Lista posts con filtros y paginación (misma semántica que el admin).
        #[tool(
            description = "List posts with optional filters and pagination. Returns {items, total, limit, offset} with the same semantics as GET /api/admin/posts."
        )]
        async fn list_posts(
            &self,
            Parameters(input): Parameters<ListPostsInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            let post_type = parse_post_type(input.post_type)?;
            let status = parse_status(input.status)?;
            let q = ListPostsQuery {
                post_type,
                status,
                limit: effective_limit(input.limit),
                offset: effective_offset(input.offset),
            };
            let (items, total) = content::list_posts(&self.state.db.read_pool, &q)
                .await
                .map_err(|e| tool_error(&e))?;
            Ok(Json(serde_json::json!({
                "items": items,
                "total": total,
                "limit": q.limit,
                "offset": q.offset,
            })))
        }

        /// Obtiene un post por id (respuesta enriquecida de admin).
        #[tool(
            description = "Get a post by id. Returns the admin-enriched post (metadata 1:1 + term_slugs) or a not_found tool error."
        )]
        async fn get_post(
            &self,
            Parameters(input): Parameters<GetPostInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            let post = content::get_admin_post(&self.state.db.read_pool, &input.id)
                .await
                .map_err(|e| tool_error(&e))?;
            serde_json::to_value(post)
                .map(Json)
                .map_err(|_| "internal_error: serialization failed".to_string())
        }

        /// Busca posts por texto completo.
        #[tool(
            description = "Full-text search over posts. `q` is required; optional post_type/status/limit/offset filters apply. Returns {items, total, limit, offset}."
        )]
        async fn search_posts(
            &self,
            Parameters(input): Parameters<SearchPostsInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            let q = input.q.trim().to_string();
            if q.is_empty() {
                return Err(invalid_input("q es requerido"));
            }
            let post_type = parse_post_type(input.post_type)?;
            let status = parse_status(input.status)?;
            let query = SearchPostsQuery {
                query: q,
                limit: effective_limit(input.limit),
                offset: effective_offset(input.offset),
                post_type,
                status,
            };
            let (items, total) = content::search_posts(&self.state.db.read_pool, &query)
                .await
                .map_err(|e| tool_error(&e))?;
            Ok(Json(serde_json::json!({
                "items": items,
                "total": total,
                "limit": query.limit,
                "offset": query.offset,
            })))
        }

        /// Crea un post y invalida el sitemap.
        #[tool(
            description = "Create a post (NewPost fields). Persists it, precompiles content_html, invalidates the sitemap, and returns the created post."
        )]
        async fn create_post(
            &self,
            Parameters(input): Parameters<NewPostInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            let new_post = input.into_new_post(&self.state).await?;
            let post = content::create_post(&self.state.db.write_pool, &new_post)
                .await
                .map_err(|e| tool_error(&e))?;
            crate::public::sitemap::invalidate(&self.state).await;
            serde_json::to_value(post)
                .map(Json)
                .map_err(|_| "internal_error: serialization failed".to_string())
        }

        /// Actualiza un post por id e invalida el sitemap.
        #[tool(
            description = "Update a post by id with NewPost fields. Invalidates the sitemap and returns the updated post."
        )]
        async fn update_post(
            &self,
            Parameters(input): Parameters<UpdatePostInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            let new_post = input.post.into_new_post(&self.state).await?;
            let post = content::update_post(&self.state.db.write_pool, &input.id, &new_post)
                .await
                .map_err(|e| tool_error(&e))?;
            crate::public::sitemap::invalidate(&self.state).await;
            serde_json::to_value(post)
                .map(Json)
                .map_err(|_| "internal_error: serialization failed".to_string())
        }

        /// Elimina un post por id e invalida el sitemap.
        #[tool(
            description = "Delete a post by id. Invalidates the sitemap and returns {ok: true}."
        )]
        async fn delete_post(
            &self,
            Parameters(input): Parameters<DeletePostInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            content::delete_post(&self.state.db.write_pool, &input.id)
                .await
                .map_err(|e| tool_error(&e))?;
            crate::public::sitemap::invalidate(&self.state).await;
            Ok(Json(serde_json::json!({ "ok": true })))
        }
    }

    #[tool_handler(router = self.tool_router)]
    impl ServerHandler for SkriboMcp {
        fn get_info(&self) -> ServerConfig {
            ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
                .with_server_info(Implementation::new(
                    "skribo",
                    env!("CARGO_PKG_VERSION"),
                ))
                .with_instructions(
                    "Skribo MCP server. Use list_posts/get_post/search_posts to read content and create_post/update_post/delete_post to manage it. Errors are returned as tool errors with stable codes (validation, not_found, conflict, unauthorized, forbidden, internal_error).",
                )
        }
    }

    /// Construye el servidor MCP como servicio Tower para el transporte
    /// Streamable HTTP, listo para `nest_service(path, …)` en el router axum.
    ///
    /// No abre puerto propio: comparte el listener existente (el guard
    /// `mcp_guard` de `web.rs` aporta el gating runtime + Bearer). La factory
    /// se invoca una vez por sesión y clona el `Arc<AppState>`, así que cada
    /// sesión ve el mismo estado que el panel admin. Las sesiones se siguen
    /// en memoria (`LocalSessionManager`) con la config por defecto del SDK.
    pub fn streamable_http_service(
        state: Arc<AppState>,
    ) -> StreamableHttpService<SkriboMcp, LocalSessionManager> {
        StreamableHttpService::new(
            move || Ok(SkriboMcp::new(state.clone())),
            Arc::new(LocalSessionManager::default()),
            StreamableHttpServerConfig::default(),
        )
    }

    /// Fallo al servir MCP por stdio.
    #[derive(Debug, thiserror::Error)]
    pub enum McpServeError {
        /// MCP desactivado en la configuración viva (`mcp.enabled == false`).
        #[error("mcp is disabled in settings (mcp.enabled=false)")]
        Disabled,
        /// El transporte configurado no es `stdio`.
        #[error("mcp transport is {0:?}, expected stdio")]
        WrongTransport(String),
        /// El handshake/arranque del transporte MCP falló.
        ///
        /// Boxeado: `ServerInitializeError` es grande y haría crecer el enum
        /// completo (`clippy::large_enum_variant`). El `Display` delega en el
        /// error interno, así que el mensaje se conserva.
        #[error("MCP stdio transport failed: {0}")]
        Handshake(#[from] Box<rmcp::service::ServerInitializeError>),
        /// La tarea del servidor terminó de forma anómala.
        #[error("MCP stdio server task failed: {0}")]
        Task(#[from] tokio::task::JoinError),
    }

    impl McpServeError {
        /// Etiqueta estable para logs (no se expone por protocolo).
        pub fn kind(&self) -> &'static str {
            match self {
                Self::Disabled => "disabled",
                Self::WrongTransport(_) => "wrong_transport",
                Self::Handshake(_) => "handshake",
                Self::Task(_) => "task",
            }
        }
    }

    /// Sirve el servidor MCP por stdin/stdout (JSON-RPC, sin ruido en stdout).
    ///
    /// Fail-closed: si `mcp.enabled == false` o `mcp.transport != "stdio"`
    /// (leídos de la configuración viva `ArcSwap`), devuelve error sin servir.
    pub async fn serve_stdio(state: Arc<AppState>) -> Result<(), McpServeError> {
        let (reader, writer) = rmcp::transport::stdio();
        serve_stdio_with(state, reader, writer).await
    }

    /// Como [`serve_stdio`] pero sobre un par reader/writer arbitrario
    /// (transporte stdio de producción y streams en memoria en tests).
    ///
    /// Aplica el mismo gating fail-closed antes de servir nada.
    pub(crate) async fn serve_stdio_with<R, W>(
        state: Arc<AppState>,
        reader: R,
        writer: W,
    ) -> Result<(), McpServeError>
    where
        R: tokio::io::AsyncRead + Send + 'static + Unpin,
        W: tokio::io::AsyncWrite + Send + 'static + Unpin,
    {
        use rmcp::ServiceExt;

        let mcp = state.settings.get().mcp.clone();
        if !mcp.enabled {
            return Err(McpServeError::Disabled);
        }
        if mcp.transport != "stdio" {
            return Err(McpServeError::WrongTransport(mcp.transport));
        }

        let running = SkriboMcp::new(state)
            .serve((reader, writer))
            .await
            .map_err(Box::new)?;
        let reason = running.waiting().await?;
        tracing::debug!(?reason, "MCP stdio transport finished");
        Ok(())
    }

    #[cfg(all(test, feature = "mcp"))]
    mod tests {
        use super::*;
        use crate::config::settings::SettingsStore;
        use crate::content;
        use crate::db::Database;
        use crate::web::AppState;
        use rmcp::handler::server::wrapper::Parameters;
        use std::sync::Arc;
        use tempfile::TempDir;

        async fn test_state() -> (Arc<AppState>, TempDir) {
            let dir = tempfile::tempdir().unwrap();
            let db_path = dir.path().join("test.db");
            let db = Database::new(&db_path).await.unwrap();
            db.migrate().await.unwrap();
            let settings = SettingsStore::new(&db).await.unwrap();
            let config = crate::config::AppConfig {
                host: "127.0.0.1".into(),
                port: 0,
                database_path: db_path.clone(),
                media_dir: dir.path().join("media"),
                log_level: "info".into(),
                log_format: "json".into(),
                trust_proxy: false,
            };
            std::fs::create_dir_all(&config.media_dir).unwrap();
            let templates = Arc::new(
                crate::public::templates::TemplateStore::new(&db)
                    .await
                    .unwrap(),
            );
            let state = Arc::new(AppState {
                db,
                config,
                settings,
                setup_lock: Arc::new(tokio::sync::Mutex::new(())),
                oidc_client: Arc::new(tokio::sync::RwLock::new(None)),
                templates,
                sitemap_cache: Arc::new(tokio::sync::RwLock::new(None)),
            });
            (state, dir)
        }

        fn sample_post(slug: &str) -> NewPostInput {
            NewPostInput {
                slug: slug.to_string(),
                post_type: "post".to_string(),
                title: "Hola".to_string(),
                summary: Some("Resumen".to_string()),
                content_md: "# Hola\n\nContenido".to_string(),
                status: Some("draft".to_string()),
                visibility: Some("public".to_string()),
                tutorial_id: None,
                chapter_order: 0,
                password_hash: None,
                template_name: None,
                podcast: None,
                software: None,
                term_slugs: vec![],
            }
        }

        #[tokio::test]
        async fn list_posts_returns_items_and_total() {
            let (state, _dir) = test_state().await;
            let mcp = SkriboMcp::new(state);
            let created = mcp
                .create_post(Parameters(sample_post("hola-mcp")))
                .await
                .unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(created.0["slug"], "hola-mcp");

            let listed = mcp
                .list_posts(Parameters(ListPostsInput {
                    post_type: None,
                    status: None,
                    limit: Some(20),
                    offset: Some(0),
                }))
                .await
                .unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(listed.0["total"], 1);
            assert_eq!(listed.0["limit"], 20);
            assert_eq!(listed.0["offset"], 0);
            let items = listed.0["items"].as_array().unwrap();
            assert_eq!(items.len(), 1);
            assert_eq!(items[0]["slug"], "hola-mcp");
        }

        #[tokio::test]
        async fn create_post_persists_and_returns_post() {
            let (state, _dir) = test_state().await;
            let mcp = SkriboMcp::new(state.clone());
            let out = mcp
                .create_post(Parameters(sample_post("persistido")))
                .await
                .unwrap_or_else(|e| panic!("{e}"));
            let id = out.0["id"].as_str().unwrap().to_string();
            assert_eq!(out.0["title"], "Hola");
            assert!(out.0["content_html"].as_str().unwrap().contains("<h1>"));

            let got = content::get_admin_post(&state.db.read_pool, &id)
                .await
                .unwrap();
            assert_eq!(got.post.slug, "persistido");
        }

        #[tokio::test]
        async fn get_post_unknown_id_is_not_found_tool_error() {
            let (state, _dir) = test_state().await;
            let mcp = SkriboMcp::new(state);
            let err = mcp
                .get_post(Parameters(GetPostInput {
                    id: "no-existe".to_string(),
                }))
                .await
                .err()
                .unwrap();
            assert!(err.starts_with("not_found:"), "{err}");
        }

        #[tokio::test]
        async fn search_posts_empty_query_is_validation_tool_error() {
            let (state, _dir) = test_state().await;
            let mcp = SkriboMcp::new(state);
            let err = mcp
                .search_posts(Parameters(SearchPostsInput {
                    q: "   ".to_string(),
                    post_type: None,
                    status: None,
                    limit: None,
                    offset: None,
                }))
                .await
                .err()
                .unwrap();
            assert!(err.starts_with("validation:"), "{err}");
        }

        #[tokio::test]
        async fn invalid_post_type_is_validation_tool_error() {
            let (state, _dir) = test_state().await;
            let mcp = SkriboMcp::new(state);
            let err = mcp
                .list_posts(Parameters(ListPostsInput {
                    post_type: Some("banana".to_string()),
                    status: None,
                    limit: None,
                    offset: None,
                }))
                .await
                .err()
                .unwrap();
            assert!(err.starts_with("validation:"), "{err}");
            assert!(err.contains("post_type inválido"), "{err}");
        }

        #[tokio::test]
        async fn create_post_rejects_non_selectable_template_name() {
            let (state, _dir) = test_state().await;
            let mcp = SkriboMcp::new(state);
            let mut input = sample_post("tpl-no-seleccionable");
            input.template_name = Some("home.html".to_string()); // allowlisted pero no seleccionable
            let err = mcp.create_post(Parameters(input)).await.err().unwrap();
            assert!(err.starts_with("validation:"), "{err}");
            assert!(
                err.contains("no es una plantilla de detalle seleccionable"),
                "{err}"
            );
        }

        #[tokio::test]
        async fn create_post_rejects_template_name_for_unsupported_post_type() {
            let (state, _dir) = test_state().await;
            let mcp = SkriboMcp::new(state);
            let mut input = sample_post("tpl-tipo-malo");
            input.post_type = "tutorial".to_string();
            input.template_name = Some("detail.html".to_string());
            let err = mcp.create_post(Parameters(input)).await.err().unwrap();
            assert!(err.starts_with("validation:"), "{err}");
            assert!(
                err.contains("solo se admite en posts de tipo post/page/note"),
                "{err}"
            );
        }

        #[tokio::test]
        async fn create_post_normalizes_empty_template_name_to_null() {
            let (state, _dir) = test_state().await;
            let mcp = SkriboMcp::new(state.clone());
            let mut input = sample_post("tpl-vacio");
            input.template_name = Some("   ".to_string());
            let out = mcp.create_post(Parameters(input)).await.unwrap();
            let id = out.0["id"].as_str().unwrap().to_string();
            let got = content::get_admin_post(&state.db.read_pool, &id)
                .await
                .unwrap();
            assert!(
                got.post.template_name.is_none(),
                "espacios deben normalizarse a NULL: {:?}",
                got.post.template_name
            );
        }

        #[tokio::test]
        async fn create_post_accepts_existing_custom_template_name() {
            let (state, _dir) = test_state().await;
            // Inserta una ad-hoc directamente en BD (como si la hubiera
            // creado el panel): v1 + fila en templates.
            let version_id = sqlx::query(
                "INSERT INTO template_versions (template_name, version, source) \
                 VALUES ('landing-mcp.html', 1, 'LANDING {{ post.title }}')",
            )
            .execute(&state.db.write_pool)
            .await
            .unwrap()
            .last_insert_rowid();
            sqlx::query(
                "INSERT INTO templates (name, current_version_id) VALUES ('landing-mcp.html', ?)",
            )
            .bind(version_id)
            .execute(&state.db.write_pool)
            .await
            .unwrap();

            let mcp = SkriboMcp::new(state.clone());
            let mut input = sample_post("con-adhoc-mcp");
            input.template_name = Some("landing-mcp.html".to_string());
            let out = mcp
                .create_post(Parameters(input))
                .await
                .unwrap_or_else(|e| panic!("la ad-hoc existente debe aceptarse: {e}"));
            let id = out.0["id"].as_str().unwrap().to_string();
            let got = content::get_admin_post(&state.db.read_pool, &id)
                .await
                .unwrap();
            assert_eq!(got.post.template_name.as_deref(), Some("landing-mcp.html"));
        }

        #[tokio::test]
        async fn create_post_rejects_custom_template_name_for_unsupported_post_type() {
            let (state, _dir) = test_state().await;
            let version_id = sqlx::query(
                "INSERT INTO template_versions (template_name, version, source) \
                 VALUES ('landing-mcp.html', 1, 'LANDING {{ post.title }}')",
            )
            .execute(&state.db.write_pool)
            .await
            .unwrap()
            .last_insert_rowid();
            sqlx::query(
                "INSERT INTO templates (name, current_version_id) VALUES ('landing-mcp.html', ?)",
            )
            .bind(version_id)
            .execute(&state.db.write_pool)
            .await
            .unwrap();

            let mcp = SkriboMcp::new(state);
            let mut input = sample_post("con-adhoc-tipo-malo");
            input.post_type = "tutorial".to_string();
            input.template_name = Some("landing-mcp.html".to_string());
            let err = mcp.create_post(Parameters(input)).await.err().unwrap();
            assert!(err.starts_with("validation:"), "{err}");
            assert!(
                err.contains("solo se admite en posts de tipo post/page/note"),
                "{err}"
            );
        }

        #[tokio::test]
        async fn serve_stdio_rejects_when_disabled() {
            let (state, _dir) = test_state().await;
            // default config: mcp.enabled == false, transport == "http"
            let err = super::serve_stdio(state).await.unwrap_err();
            assert!(matches!(err, super::McpServeError::Disabled));
            assert_eq!(err.kind(), "disabled");
        }

        #[tokio::test]
        async fn serve_stdio_rejects_wrong_transport() {
            let (state, _dir) = test_state().await;
            state
                .settings
                .set_many(&[
                    ("mcp.enabled", "true", false, "mcp", None),
                    ("mcp.transport", "http", false, "mcp", None),
                ])
                .await
                .unwrap();
            let err = super::serve_stdio(state).await.unwrap_err();
            assert!(matches!(err, super::McpServeError::WrongTransport(ref t) if t == "http"));
            assert_eq!(err.kind(), "wrong_transport");
        }

        #[tokio::test]
        async fn stdio_transport_roundtrip_lists_tools() {
            use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

            let (state, _dir) = test_state().await;
            state
                .settings
                .set_many(&[
                    ("mcp.enabled", "true", false, "mcp", None),
                    ("mcp.transport", "stdio", false, "mcp", None),
                ])
                .await
                .unwrap();
            let (client_io, server_io) = tokio::io::duplex(64 * 1024);
            let (server_read, server_write) = tokio::io::split(server_io);

            let server = tokio::spawn(async move {
                super::serve_stdio_with(state, server_read, server_write).await
            });

            let (client_read, mut client_write) = tokio::io::split(client_io);
            let mut lines = BufReader::new(client_read).lines();

            // initialize
            let init = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2024-11-05",
                    "capabilities": {},
                    "clientInfo": { "name": "test", "version": "0.0.0" }
                }
            });
            client_write
                .write_all(
                    format!(
                        "{}
",
                        init
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
            client_write.flush().await.unwrap();

            let init_line = lines.next_line().await.unwrap().expect("init response");
            let init_resp: serde_json::Value = serde_json::from_str(&init_line).unwrap();
            assert_eq!(init_resp["id"], 1);
            assert!(init_resp["result"]["serverInfo"]["name"] == "skribo");

            // initialized notification
            let initialized = serde_json::json!({
                "jsonrpc": "2.0",
                "method": "notifications/initialized"
            });
            client_write
                .write_all(
                    format!(
                        "{}
",
                        initialized
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
            client_write.flush().await.unwrap();

            // tools/list
            let list = serde_json::json!({
                "jsonrpc": "2.0",
                "id": 2,
                "method": "tools/list",
                "params": {}
            });
            client_write
                .write_all(
                    format!(
                        "{}
",
                        list
                    )
                    .as_bytes(),
                )
                .await
                .unwrap();
            client_write.flush().await.unwrap();

            let list_line = lines
                .next_line()
                .await
                .unwrap()
                .expect("tools/list response");
            let list_resp: serde_json::Value = serde_json::from_str(&list_line).unwrap();
            assert_eq!(list_resp["id"], 2);
            let tools = list_resp["result"]["tools"]
                .as_array()
                .expect("tools array");
            let names: Vec<String> = tools
                .iter()
                .map(|t| t["name"].as_str().unwrap().to_string())
                .collect();
            for expected in [
                "list_posts",
                "get_post",
                "search_posts",
                "create_post",
                "update_post",
                "delete_post",
            ] {
                assert!(
                    names.iter().any(|n| n == expected),
                    "missing tool {expected} in {names:?}"
                );
            }
            assert_eq!(names.len(), 6, "expected exactly 6 tools, got {names:?}");

            // Cerrar el lado cliente para que el servidor termine limpio.
            drop(client_write);
            drop(lines);
            let served = tokio::time::timeout(std::time::Duration::from_secs(2), server)
                .await
                .expect("server should finish after client disconnect")
                .expect("server task should not panic");
            served.expect("serve_stdio_with should succeed");
        }
    }
}

#[cfg(feature = "mcp")]
// El binario compila `mod mcp` en privado y no nombra estos tipos: el
// re-export solo se usa vía la lib. Alcance mínimo a esta línea.
#[allow(unused_imports)]
pub use enabled::{serve_stdio, streamable_http_service, McpServeError, SkriboMcp};
