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
    use sqlx::Row;

    use crate::content::{episode_repo, series_repo};
    use crate::error::AppError;
    use crate::models::episode::EpisodeStatus;
    use crate::models::meta::{AudioMeta, EpisodeMeta, SoftwareMeta, VideoMeta};
    use crate::models::SeriesType;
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

    fn parse_episode_status(value: Option<String>) -> Result<Option<EpisodeStatus>, String> {
        match value {
            Some(s) => match s.to_lowercase().as_str() {
                "draft" => Ok(Some(EpisodeStatus::Draft)),
                "published" => Ok(Some(EpisodeStatus::Published)),
                "scheduled" => Ok(Some(EpisodeStatus::Scheduled)),
                "archived" => Ok(Some(EpisodeStatus::Archived)),
                _ => Err(invalid_input(&format!("status inválido: {s}"))),
            },
            None => Ok(None),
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
    pub struct ListEpisodesInput {
        /// ID de la serie (requerida).
        pub series_id: i64,
        /// Estado (draft, published, scheduled, archived).
        pub status: Option<String>,
        /// Tamaño de página (por defecto 20).
        pub limit: Option<i64>,
        /// Desplazamiento (por defecto 0).
        pub offset: Option<i64>,
    }

    #[derive(Debug, Deserialize, schemars::JsonSchema)]
    pub struct GetEpisodeInput {
        /// Identificador del episodio.
        pub id: String,
    }

    #[derive(Debug, Deserialize, schemars::JsonSchema)]
    pub struct SearchEpisodesInput {
        /// Consulta de texto a buscar (opcional).
        pub q: Option<String>,
        /// ID de la serie (opcional).
        pub series_id: Option<i64>,
        /// Tamaño de página (por defecto 50).
        pub limit: Option<i64>,
        /// Desplazamiento (por defecto 0).
        pub offset: Option<i64>,
    }

    #[derive(Debug, Deserialize, schemars::JsonSchema)]
    pub struct DeleteEpisodeInput {
        /// Identificador del episodio a eliminar.
        pub id: String,
    }

    #[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
    pub struct AudioMetaInput {
        pub url: String,
        #[serde(default)]
        pub duration: Option<i32>,
        #[serde(default)]
        pub guid: Option<String>,
        #[serde(default)]
        pub size_bytes: Option<i64>,
        #[serde(default)]
        pub mime: Option<String>,
    }

    impl From<AudioMetaInput> for AudioMeta {
        fn from(value: AudioMetaInput) -> Self {
            Self {
                url: value.url,
                duration: value.duration,
                guid: value.guid,
                size_bytes: value.size_bytes,
                mime: value.mime,
            }
        }
    }

    #[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
    pub struct VideoMetaInput {
        pub url: String,
        pub platform: String,
        #[serde(default)]
        pub embed_id: Option<String>,
        #[serde(default)]
        pub duration: Option<i32>,
    }

    impl From<VideoMetaInput> for VideoMeta {
        fn from(value: VideoMetaInput) -> Self {
            let platform = match value.platform.to_lowercase().as_str() {
                "youtube" => crate::models::meta::VideoPlatform::Youtube,
                "peertube" => crate::models::meta::VideoPlatform::PeerTube,
                _ => crate::models::meta::VideoPlatform::Direct,
            };
            Self {
                url: value.url,
                platform,
                embed_id: value.embed_id,
                duration: value.duration,
            }
        }
    }

    #[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
    pub struct SoftwareMetaInput {
        #[serde(default)]
        pub repo_url: Option<String>,
        #[serde(default)]
        pub license: Option<String>,
        #[serde(default)]
        pub category: Option<String>,
        #[serde(default)]
        pub stars: Option<i32>,
        #[serde(default)]
        pub language: Option<String>,
    }

    impl From<SoftwareMetaInput> for SoftwareMeta {
        fn from(value: SoftwareMetaInput) -> Self {
            Self {
                repo_url: value.repo_url,
                license: value.license,
                category: value.category,
                stars: value.stars,
                language: value.language,
            }
        }
    }

    #[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
    pub struct EpisodeMetaInput {
        #[serde(default)]
        pub audio: Option<AudioMetaInput>,
        #[serde(default)]
        pub video: Option<VideoMetaInput>,
        #[serde(default)]
        pub software: Option<SoftwareMetaInput>,
        #[serde(default)]
        pub gist_id: Option<String>,
        #[serde(default)]
        pub toc: Vec<serde_json::Value>,
        #[serde(default)]
        pub custom: serde_json::Value,
    }

    impl EpisodeMetaInput {
        fn to_episode_meta(&self) -> EpisodeMeta {
            EpisodeMeta {
                audio: self.audio.as_ref().map(|a| a.clone().into()),
                video: self.video.as_ref().map(|v| v.clone().into()),
                software: self.software.as_ref().map(|s| s.clone().into()),
                gist_id: self.gist_id.clone(),
                toc: self
                    .toc
                    .iter()
                    .map(|t| serde_json::from_value(t.clone()).unwrap_or_default())
                    .collect(),
                custom: self.custom.clone(),
            }
        }
    }

    #[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
    pub struct NewEpisodeInput {
        pub series_id: i64,
        #[serde(default)]
        pub number: Option<i32>,
        #[serde(default)]
        pub season: Option<i16>,
        pub title: String,
        #[serde(default)]
        pub content_md: String,
        #[serde(default)]
        pub excerpt: Option<String>,
        #[serde(default)]
        pub status: Option<String>,
        #[serde(default)]
        pub meta: Option<EpisodeMetaInput>,
    }

    impl NewEpisodeInput {
        async fn to_new_episode(
            &self,
            state: &Arc<AppState>,
        ) -> Result<episode_repo::NewEpisode, String> {
            let series = series_repo::get_by_id(&state.db.read_pool, &self.series_id.to_string())
                .await
                .map_err(|_| invalid_input(&format!("serie {} no encontrada", self.series_id)))?;

            let number = self.number.unwrap_or(
                episode_repo::next_number(&state.db.read_pool, self.series_id)
                    .await
                    .map_err(|e| tool_error(&e))?,
            );
            let season = self.season.unwrap_or(series.default_season);
            let slug = slugify(&self.title);

            if slug.is_empty() {
                return Err(invalid_input("el slug derivado del título es vacío"));
            }

            let status = match self.status.as_deref() {
                Some(s) => s
                    .parse::<EpisodeStatus>()
                    .map_err(|_| invalid_input(&format!("status inválido: {s}")))?,
                None => EpisodeStatus::Draft,
            };

            let meta = self
                .meta
                .as_ref()
                .map(|m| m.to_episode_meta())
                .unwrap_or_default();

            // Valida meta por tipo de serie
            #[allow(clippy::collapsible_match)]
            match series.r#type {
                SeriesType::Podcast => {
                    if meta.audio.is_none() {
                        return Err(invalid_input("meta de audio requerida para serie podcast"));
                    }
                }
                SeriesType::Show => {
                    if meta.video.is_none() {
                        return Err(invalid_input("meta de video requerida para serie show"));
                    }
                }
                _ => {}
            }

            let rendered = crate::markdown::render_markdown(&self.content_md);

            Ok(episode_repo::NewEpisode {
                series_id: Some(self.series_id),
                number,
                season,
                slug,
                title: self.title.clone(),
                content_md: self.content_md.clone(),
                content_html: rendered.html,
                excerpt: self.excerpt.clone(),
                seo_title: None,
                seo_description: None,
                seo_json_ld: None,
                status,
                published_at: None,
                scheduled_at: None,
                meta,
                sort_order: 0,
                template: None,
            })
        }
    }

    fn slugify(title: &str) -> String {
        let mut s = String::new();
        let mut prev_dash = false;
        for ch in title.trim().to_lowercase().chars() {
            let c = if ch.is_ascii_alphanumeric() { ch } else { '-' };
            if c == '-' {
                if !prev_dash && !s.is_empty() {
                    s.push('-');
                    prev_dash = true;
                }
            } else {
                s.push(c);
                prev_dash = false;
            }
        }
        while s.ends_with('-') {
            s.pop();
        }
        if s.is_empty() {
            "episode".to_string()
        } else {
            s
        }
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

        /// Lista episodios de una serie con filtros y paginación.
        #[tool(
            description = "List episodes of a series with optional status filter and pagination. Returns {items, total, limit, offset}."
        )]
        async fn list_episodes(
            &self,
            Parameters(input): Parameters<ListEpisodesInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            let status = parse_episode_status(input.status)?;
            let (items, total) = episode_repo::list_by_series(
                &self.state.db.read_pool,
                input.series_id,
                episode_repo::EpisodeListFilter {
                    status,
                    limit: Some(effective_limit(input.limit)),
                    offset: Some(effective_offset(input.offset)),
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| tool_error(&e))?;

            Ok(Json(serde_json::json!({
                "items": items,
                "total": total,
                "limit": effective_limit(input.limit),
                "offset": effective_offset(input.offset),
            })))
        }

        /// Obtiene un episodio por id.
        #[tool(
            description = "Get an episode by id. Returns the episode or a not_found tool error."
        )]
        async fn get_episode(
            &self,
            Parameters(input): Parameters<GetEpisodeInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            let episode = episode_repo::get_by_id(&self.state.db.read_pool, &input.id)
                .await
                .map_err(|e| tool_error(&e))?;
            serde_json::to_value(episode)
                .map(Json)
                .map_err(|_| "internal_error: serialization failed".to_string())
        }

        /// Busca episodios por texto completo.
        #[tool(
            description = "Full-text search over episodes. `q` is optional; optional series_id/limit/offset filters apply. Returns {items, total, limit, offset}."
        )]
        async fn search_episodes(
            &self,
            Parameters(input): Parameters<SearchEpisodesInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            let limit = effective_limit(input.limit).clamp(1, 200);
            let offset = effective_offset(input.offset);
            let q_str = input.q.map(|s| s.trim().to_string()).unwrap_or_default();

            let (items, total): (Vec<serde_json::Value>, i64) = if q_str.is_empty() {
                // Sin query, devolver todos episodios (paginado) ordenado por fecha desc.
                let rows = sqlx::query(
                    "SELECT e.id, e.series_id, e.title, e.slug, e.number, e.season, \
                       e.excerpt, e.content_html, e.status, e.published_at, e.updated_at, \
                       e.scheduled_at, e.created_at, e.meta \
                 FROM episodes e \
                 WHERE (? = 0 OR e.series_id = ?) \
                 ORDER BY COALESCE(e.published_at, e.created_at) DESC \
                 LIMIT ? OFFSET ?",
                )
                .bind(if input.series_id.is_some() { 1 } else { 0 })
                .bind(input.series_id)
                .bind(limit)
                .bind(offset)
                .fetch_all(&self.state.db.read_pool)
                .await
                .map_err(AppError::Database)
                .map_err(|e| tool_error(&e))?;

                let total_row =
                    sqlx::query("SELECT COUNT(*) FROM episodes WHERE (? = 0 OR series_id = ?)")
                        .bind(if input.series_id.is_some() { 1 } else { 0 })
                        .bind(input.series_id)
                        .fetch_one(&self.state.db.read_pool)
                        .await
                        .map_err(AppError::Database)
                        .map_err(|e| tool_error(&e))?;
                let total: i64 = total_row.try_get(0).unwrap_or(0);

                (rows.iter().map(|r| {
                    let meta_json = r.try_get::<String, _>("meta").unwrap_or_else(|_| "{}".to_string());
                    serde_json::json!({
                        "id": r.try_get::<i64, _>("id").unwrap_or(0),
                        "series_id": r.try_get::<i64, _>("series_id").unwrap_or(0),
                        "title": r.try_get::<String, _>("title").unwrap_or_else(|_| "".to_string()),
                        "slug": r.try_get::<String, _>("slug").unwrap_or_else(|_| "".to_string()),
                        "number": r.try_get::<i64, _>("number").unwrap_or(0),
                        "season": r.try_get::<i64, _>("season").unwrap_or(0),
                        "excerpt": r.try_get::<String, _>("excerpt").unwrap_or_else(|_| "".to_string()),
                        "content_html": r.try_get::<String, _>("content_html").unwrap_or_else(|_| "".to_string()),
                        "status": r.try_get::<String, _>("status").unwrap_or_else(|_| "draft".to_string()),
                        "published_at": r.try_get::<Option<String>, _>("published_at").unwrap_or(None),
                        "updated_at": r.try_get::<String, _>("updated_at").unwrap_or_else(|_| "".to_string()),
                        "scheduled_at": r.try_get::<Option<String>, _>("scheduled_at").unwrap_or(None),
                        "created_at": r.try_get::<String, _>("created_at").unwrap_or_else(|_| "".to_string()),
                        "meta": serde_json::from_str::<serde_json::Value>(&meta_json).unwrap_or(serde_json::json!({})),
                    })
                }).collect(), total)
            } else {
                // Con query, usa FTS5 ranking via episodes_fts.
                let query = r#"
                    SELECT e.id, e.series_id, e.title, e.slug, e.number, e.season, \
                           e.excerpt, e.content_html, e.status, e.published_at, e.updated_at, \
                           e.scheduled_at, e.created_at, e.meta, \
                           bm25(episodes_fts) AS rank
                    FROM episodes_fts f
                    JOIN episodes e ON e.id = f.episode_id
                    WHERE episodes_fts MATCH ?
                      AND (? = 0 OR e.series_id = ?)
                    ORDER BY rank
                    LIMIT ? OFFSET ?
                "#;

                let rows = sqlx::query(query)
                    .bind(&q_str)
                    .bind(if input.series_id.is_some() { 1 } else { 0 })
                    .bind(input.series_id)
                    .bind(limit)
                    .bind(offset)
                    .fetch_all(&self.state.db.read_pool)
                    .await
                    .map_err(AppError::Database)
                    .map_err(|e| tool_error(&e))?;

                let count_query = "SELECT COUNT(*) FROM episodes_fts WHERE episodes_fts MATCH ?";
                let count_row = sqlx::query(count_query)
                    .bind(&q_str)
                    .fetch_one(&self.state.db.read_pool)
                    .await
                    .map_err(AppError::Database)
                    .map_err(|e| tool_error(&e))?;
                let total = count_row.try_get::<i64, _>("COUNT(*)").unwrap_or(0);

                (rows.iter().map(|r| {
                    let meta_json = r.try_get::<String, _>("meta").unwrap_or_else(|_| "{}".to_string());
                    serde_json::json!({
                        "id": r.try_get::<i64, _>("id").unwrap_or(0),
                        "series_id": r.try_get::<i64, _>("series_id").unwrap_or(0),
                        "title": r.try_get::<String, _>("title").unwrap_or_else(|_| "".to_string()),
                        "slug": r.try_get::<String, _>("slug").unwrap_or_else(|_| "".to_string()),
                        "number": r.try_get::<i64, _>("number").unwrap_or(0),
                        "season": r.try_get::<i64, _>("season").unwrap_or(0),
                        "excerpt": r.try_get::<String, _>("excerpt").unwrap_or_else(|_| "".to_string()),
                        "content_html": r.try_get::<String, _>("content_html").unwrap_or_else(|_| "".to_string()),
                        "status": r.try_get::<String, _>("status").unwrap_or_else(|_| "draft".to_string()),
                        "published_at": r.try_get::<Option<String>, _>("published_at").unwrap_or(None),
                        "updated_at": r.try_get::<String, _>("updated_at").unwrap_or_else(|_| "".to_string()),
                        "scheduled_at": r.try_get::<Option<String>, _>("scheduled_at").unwrap_or(None),
                        "created_at": r.try_get::<String, _>("created_at").unwrap_or_else(|_| "".to_string()),
                        "meta": serde_json::from_str::<serde_json::Value>(&meta_json).unwrap_or(serde_json::json!({})),
                    })
                }).collect(), total)
            };

            Ok(Json(serde_json::json!({
                "items": items,
                "total": total,
                "limit": limit,
                "offset": offset,
            })))
        }

        /// Crea un episodio y invalida el sitemap.
        #[tool(
            description = "Create an episode (NewEpisode fields). Persists it, precompiles content_html, invalidates the sitemap, and returns the created episode."
        )]
        async fn create_episode(
            &self,
            Parameters(input): Parameters<NewEpisodeInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            let new_episode = input.to_new_episode(&self.state).await?;
            let episode = episode_repo::create(&self.state.db.write_pool, &new_episode)
                .await
                .map_err(|e| tool_error(&e))?;
            crate::public::sitemap::invalidate(&self.state).await;
            serde_json::to_value(episode)
                .map(Json)
                .map_err(|_| "internal_error: serialization failed".to_string())
        }

        /// Actualiza un episodio por id e invalida el sitemap.
        #[tool(
            description = "Update an episode by id with NewEpisode fields. Invalidates the sitemap and returns the updated episode."
        )]
        async fn update_episode(
            &self,
            Parameters(input): Parameters<UpdateEpisodeInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            let new_episode = input.episode.to_new_episode(&self.state).await?;
            let episode = episode_repo::update(&self.state.db.write_pool, &input.id, &new_episode)
                .await
                .map_err(|e| tool_error(&e))?;
            crate::public::sitemap::invalidate(&self.state).await;
            serde_json::to_value(episode)
                .map(Json)
                .map_err(|_| "internal_error: serialization failed".to_string())
        }

        /// Elimina un episodio por id e invalida el sitemap.
        #[tool(
            description = "Delete an episode by id. Invalidates the sitemap and returns {ok: true}."
        )]
        async fn delete_episode(
            &self,
            Parameters(input): Parameters<DeleteEpisodeInput>,
        ) -> Result<Json<serde_json::Value>, String> {
            episode_repo::delete(&self.state.db.write_pool, &input.id)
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
                    "Skribo MCP server. Use list_episodes/get_episode/search_episodes to read content and create_episode/update_episode/delete_episode to manage it. Errors are returned as tool errors with stable codes (validation, not_found, conflict, unauthorized, forbidden, internal_error).",
                )
        }
    }

    /// Entrada de actualización de episodio: id + campos del episodio.
    #[derive(Debug, Clone, Deserialize, schemars::JsonSchema)]
    pub struct UpdateEpisodeInput {
        /// Identificador del episodio a actualizar.
        pub id: String,
        #[serde(flatten)]
        pub episode: NewEpisodeInput,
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
                events: crate::events::EventBus::new(),
                contact_rate_limiter: Arc::new(crate::public::contact::ContactRateLimiter::new(
                    100,
                )),
                contact_sender_override: None,
            });
            (state, dir)
        }

        async fn create_test_series(state: &Arc<AppState>) -> i64 {
            let new_series = series_repo::NewSeries {
                slug: "test-series".to_string(),
                r#type: SeriesType::Show,
                title: "Test Series".to_string(),
                description: Some("A test series".to_string()),
                description_html: None,
                cover_image: None,
                seo_title: None,
                seo_description: None,
                seo_json_ld: None,
                intro_content_md: None,
                intro_content_html: None,
                allow_comments_on_intro: false,
                default_season: 1,
                status: crate::models::series::SeriesStatus::Published,
                template: None,
                episode_template: None,
            };
            let series = series_repo::create(&state.db.write_pool, &new_series)
                .await
                .unwrap();
            series.id
        }

        fn sample_episode_input(series_id: i64) -> NewEpisodeInput {
            NewEpisodeInput {
                series_id,
                number: Some(1),
                season: Some(1),
                title: "Test Episode".to_string(),
                content_md: "# Test Episode\n\nContent".to_string(),
                excerpt: Some("Excerpt".to_string()),
                status: Some("draft".to_string()),
                meta: Some(EpisodeMetaInput {
                    video: Some(VideoMetaInput {
                        url: "https://www.youtube.com/watch?v=test123".to_string(),
                        platform: "youtube".to_string(),
                        embed_id: Some("test123".to_string()),
                        duration: None,
                    }),
                    audio: None,
                    software: None,
                    gist_id: None,
                    toc: vec![],
                    custom: serde_json::json!({}),
                }),
            }
        }

        #[tokio::test]
        async fn list_episodes_returns_items_and_total() {
            let (state, _dir) = test_state().await;
            let series_id = create_test_series(&state).await;
            let mcp = SkriboMcp::new(state);
            let created = mcp
                .create_episode(Parameters(sample_episode_input(series_id)))
                .await
                .unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(created.0["title"], "Test Episode");

            let listed = mcp
                .list_episodes(Parameters(ListEpisodesInput {
                    series_id,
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
            assert_eq!(items[0]["title"], "Test Episode");
        }

        #[tokio::test]
        async fn create_episode_persists_and_returns_episode() {
            let (state, _dir) = test_state().await;
            let series_id = create_test_series(&state).await;
            let mcp = SkriboMcp::new(state.clone());
            let out = mcp
                .create_episode(Parameters(sample_episode_input(series_id)))
                .await
                .unwrap_or_else(|e| panic!("{e}"));
            let id = out.0["id"].as_i64().unwrap().to_string();
            assert_eq!(out.0["title"], "Test Episode");
            assert!(out.0["content_html"].as_str().unwrap().contains("<h1>"));

            let got = episode_repo::get_by_id(&state.db.read_pool, &id)
                .await
                .unwrap();
            assert_eq!(got.title, "Test Episode");
        }

        #[tokio::test]
        async fn get_episode_unknown_id_is_not_found_tool_error() {
            let (state, _dir) = test_state().await;
            let mcp = SkriboMcp::new(state);
            let err = mcp
                .get_episode(Parameters(GetEpisodeInput {
                    id: "no-existe".to_string(),
                }))
                .await
                .err()
                .unwrap();
            assert!(err.starts_with("not_found:"), "{err}");
        }

        #[tokio::test]
        async fn search_episodes_empty_query_returns_all() {
            let (state, _dir) = test_state().await;
            let series_id = create_test_series(&state).await;
            let mcp = SkriboMcp::new(state);

            let result = mcp
                .search_episodes(Parameters(SearchEpisodesInput {
                    q: None,
                    series_id: Some(series_id),
                    limit: None,
                    offset: None,
                }))
                .await
                .unwrap_or_else(|e| panic!("{e}"));

            // Should return 0 items initially
            assert_eq!(result.0["total"], 0);
        }

        #[tokio::test]
        async fn invalid_episode_status_is_validation_tool_error() {
            let (state, _dir) = test_state().await;
            let series_id = create_test_series(&state).await;
            let mcp = SkriboMcp::new(state);
            let err = mcp
                .list_episodes(Parameters(ListEpisodesInput {
                    series_id,
                    status: Some("banana".to_string()),
                    limit: None,
                    offset: None,
                }))
                .await
                .err()
                .unwrap();
            assert!(err.starts_with("validation:"), "{err}");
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
                "list_episodes",
                "get_episode",
                "search_episodes",
                "create_episode",
                "update_episode",
                "delete_episode",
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
