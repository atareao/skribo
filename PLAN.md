# Refactorización completa del modelo de datos de Skribo — Implementation Plan

## Objetivo

Transformar el modelo actual plano (`posts` con 7 `post_type`) a un modelo jerárquico **Series → Episodios** con 3 tipos de serie (`post`, `podcast`, `show`), manteniendo compatibilidad SEO/URLs, búsqueda unificada, comentarios federados y página de contacto simple.

## Arquitectura

Contenedor lógico `series` + contenido real en `episodes` (con `meta` JSONB unificado), más tablas `pages` y `comments`; FTS5 unificado sobre episodios. Público SSR con MiniJinja y admin SPA React 19 + Ant Design v6, sin config por ficheros (solo `settings` en BD).

## Tareas

### 1. Esquema SQL Final (SQLite + SQLx)

#### 1.1 Tablas nuevas

```

## Phase 5 — Comments + Federación Mastodon (T5.1–T5.7) — CERRADA (2026-12-17)

**Implementación**
- T5.1: `src/content/comment_repo.rs` (CommentFilter, list, count_pending, reply, create_from_activitypub).
- T5.2: Handler público `POST /{series_slug}/{identifier}/comments/` en `src/public/handlers.rs` (form, validación, ip_hash sha256, rate-limit ≥10/h, pending, evento CommentCreated). Handlers admin en `src/api/comments.rs` + rutas en `src/api.rs::admin_routes`.
- T5.3: Bus de eventos `src/events/{mod,comment}.rs` (Event::CommentCreated, CommentApproved, CommentSpammed).
- T5.4: `src/integrations/mastodon.rs` (federate_comment_to_mastodon vía API REST Mastodon).
- T5.5: `src/public/inbox.rs` (parsea Create/Note, deduplica).
- T5.7: Hilo solo Approved en `templates/episode.html` y `templates/series.html` (intro).

**Verificación**
- `cargo fmt --check` OK, `cargo clippy --all-targets -- -D warnings` limpio, `cargo test --no-fail-fast`: **41 targets · 754 passed / 0 failed**.
- Auditoría `@rust-reviewer` del slice T5.1–T5.4: APROBADO, 0 bloqueantes.

**Deuda registrada**
- Firma HTTP ActivityPub (inbox) pendiente.
- `CommentsDashboard` (admin-ui) aún no existe.
- Federación vía REST no ActivityPub directa.
- Rate-limit sin IP real detrás de proxy mal configurado.
```sql
-- Series: contenedor lógico
CREATE TABLE series (
  id INTEGER PRIMARY KEY,
  slug TEXT NOT NULL UNIQUE,           -- URL base: /blog/, /podcast/atareao/, /docker/
  type TEXT NOT NULL CHECK (type IN ('post','podcast','show')),
  title TEXT NOT NULL,
  description TEXT,                    -- Markdown
  description_html TEXT,               -- precompilado
  cover_image TEXT,                    -- ruta en MEDIA_DIR
  seo_title TEXT,
  seo_description TEXT,
  seo_json_ld TEXT,                    -- JSON-LD pregenerado
  intro_content_md TEXT,               -- "post que explica la serie" (opcional)
  intro_content_html TEXT,             -- precompilado
  allow_comments_on_intro BOOLEAN DEFAULT 0,
  default_season INTEGER DEFAULT 1,    -- para series tipo post (blog=año)
  sort_order INTEGER DEFAULT 0,        -- orden en listados admin
  status TEXT NOT NULL DEFAULT 'published' CHECK (status IN ('draft','published','archived')),
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_series_type_status ON series(type, status);

-- Episodios: el contenido real (unifica posts, podcast_episodes, tutoriales, software)
CREATE TABLE episodes (
  id INTEGER PRIMARY KEY,
  series_id INTEGER NOT NULL REFERENCES series(id) ON DELETE CASCADE,
  number INTEGER NOT NULL,             -- global a la serie: 1,2,3... NO resetea por temporada
  season INTEGER NOT NULL DEFAULT 1,   -- empieza en 1, solo agrupación visual
  slug TEXT NOT NULL,                  -- único por serie
  title TEXT NOT NULL,
  content_md TEXT NOT NULL,            -- Markdown original
  content_html TEXT NOT NULL,          -- precompilado (comrak + syntect + ammonia + gist + TOC)
  excerpt TEXT,                        -- resumen para listados/SEO
  seo_title TEXT,
  seo_description TEXT,
  seo_json_ld TEXT,                    -- JSON-LD tipado por series.type
  status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','published','scheduled','archived')),
  published_at TIMESTAMP,              -- NULL = borrador
  scheduled_at TIMESTAMP,              -- para publicación programada
  meta JSONB NOT NULL DEFAULT '{}',    -- metadatos unificados (ver §1.3)
  sort_order INTEGER DEFAULT 0,        -- orden dentro de temporada (igual que number salvo reorden)
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE UNIQUE INDEX uq_episodes_series_slug ON episodes(series_id, slug);
CREATE UNIQUE INDEX uq_episodes_series_number ON episodes(series_id, number);
CREATE INDEX idx_episodes_series_status_pub ON episodes(series_id, status, published_at);
CREATE INDEX idx_episodes_season ON episodes(series_id, season);

-- Páginas estáticas (ex post_type='page')
CREATE TABLE pages (
  id INTEGER PRIMARY KEY,
  slug TEXT NOT NULL UNIQUE,           -- único global: /contacto/, /sobre-mi/
  title TEXT NOT NULL,
  content_md TEXT NOT NULL,
  content_html TEXT NOT NULL,
  seo_title TEXT,
  seo_description TEXT,
  seo_json_ld TEXT,
  status TEXT NOT NULL DEFAULT 'published' CHECK (status IN ('draft','published','archived')),
  template TEXT DEFAULT 'page.html.j2', -- plantilla MiniJinja
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- Comentarios (en episodios; intro de serie = episode number=0 virtual)
CREATE TABLE comments (
  id INTEGER PRIMARY KEY,
  episode_id INTEGER NOT NULL REFERENCES episodes(id) ON DELETE CASCADE,
  parent_id INTEGER REFERENCES comments(id) ON DELETE CASCADE,  -- hilos
  author_name TEXT NOT NULL,
  author_email TEXT,                 -- opcional, para notificar
  author_url TEXT,
  content_md TEXT NOT NULL,
  content_html TEXT NOT NULL,        -- sanitizado ammonia
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','approved','spam')),
  mastodon_url TEXT,                 -- URL original si viene de federación
  mastodon_account TEXT,             -- @usuario@instancia
  ip_hash TEXT,                      -- hash IP para rate-limit básico
  user_agent TEXT,
  created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
  updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
CREATE INDEX idx_comments_episode_status ON comments(episode_id, status);
CREATE INDEX idx_comments_parent ON comments(parent_id);
CREATE INDEX idx_comments_status_created ON comments(status, created_at);

-- Redirects (existente, extendido)
ALTER TABLE redirects ADD COLUMN series_id INTEGER REFERENCES series(id) ON DELETE SET NULL;
ALTER TABLE redirects ADD COLUMN pattern TEXT;  -- ej: 'episodio/{number}' -> 'episodio/{slug}'
CREATE INDEX idx_redirects_series ON redirects(series_id);
```

## Phase 5 — Comments + Federación Mastodon (T5.1–T5.7) — CERRADA (2026-12-17)

**Implementación**
- T5.1: `src/content/comment_repo.rs` (CommentFilter, list, count_pending, reply, create_from_activitypub).
- T5.2: Handler público `POST /{series_slug}/{identifier}/comments/` en `src/public/handlers.rs` (form, validación, ip_hash sha256, rate-limit ≥10/h, pending, evento CommentCreated). Handlers admin en `src/api/comments.rs` + rutas en `src/api.rs::admin_routes`.
- T5.3: Bus de eventos `src/events/{mod,comment}.rs` (Event::CommentCreated, CommentApproved, CommentSpammed).
- T5.4: `src/integrations/mastodon.rs` (federate_comment_to_mastodon vía API REST Mastodon).
- T5.5: `src/public/inbox.rs` (parsea Create/Note, deduplica).
- T5.7: Hilo solo Approved en `templates/episode.html` y `templates/series.html` (intro).

**Verificación**
- `cargo fmt --check` OK, `cargo clippy --all-targets -- -D warnings` limpio, `cargo test --no-fail-fast`: **41 targets · 754 passed / 0 failed**.
- Auditoría `@rust-reviewer` del slice T5.1–T5.4: APROBADO, 0 bloqueantes.

**Deuda registrada**
- Firma HTTP ActivityPub (inbox) pendiente.
- `CommentsDashboard` (admin-ui) aún no existe.
- Federación vía REST no ActivityPub directa.
- Rate-limit sin IP real detrás de proxy mal configurado.
```

#### 1.2 FTS5 Unificado

```

## Phase 5 — Comments + Federación Mastodon (T5.1–T5.7) — CERRADA (2026-12-17)

**Implementación**
- T5.1: `src/content/comment_repo.rs` (CommentFilter, list, count_pending, reply, create_from_activitypub).
- T5.2: Handler público `POST /{series_slug}/{identifier}/comments/` en `src/public/handlers.rs` (form, validación, ip_hash sha256, rate-limit ≥10/h, pending, evento CommentCreated). Handlers admin en `src/api/comments.rs` + rutas en `src/api.rs::admin_routes`.
- T5.3: Bus de eventos `src/events/{mod,comment}.rs` (Event::CommentCreated, CommentApproved, CommentSpammed).
- T5.4: `src/integrations/mastodon.rs` (federate_comment_to_mastodon vía API REST Mastodon).
- T5.5: `src/public/inbox.rs` (parsea Create/Note, deduplica).
- T5.7: Hilo solo Approved en `templates/episode.html` y `templates/series.html` (intro).

**Verificación**
- `cargo fmt --check` OK, `cargo clippy --all-targets -- -D warnings` limpio, `cargo test --no-fail-fast`: **41 targets · 754 passed / 0 failed**.
- Auditoría `@rust-reviewer` del slice T5.1–T5.4: APROBADO, 0 bloqueantes.

**Deuda registrada**
- Firma HTTP ActivityPub (inbox) pendiente.
- `CommentsDashboard` (admin-ui) aún no existe.
- Federación vía REST no ActivityPub directa.
- Rate-limit sin IP real detrás de proxy mal configurado.
```sql
CREATE VIRTUAL TABLE episodes_fts USING fts5(
  series_id UNINDEXED,
  episode_id UNINDEXED,
  episode_number UNINDEXED,
  season UNINDEXED,
  title,
  content_html,
  meta,
  tokenize = 'unicode61 remove_diacritics 2'
);

-- Triggers para sincronizar
CREATE TRIGGER episodes_fts_ai AFTER INSERT ON episodes BEGIN
  INSERT INTO episodes_fts(series_id, episode_id, episode_number, season, title, content_html, meta)
  VALUES (new.series_id, new.id, new.number, new.season, new.title, new.content_html, new.meta);
END;

CREATE TRIGGER episodes_fts_ad AFTER DELETE ON episodes BEGIN
  DELETE FROM episodes_fts WHERE episode_id = old.id;
END;

CREATE TRIGGER episodes_fts_au AFTER UPDATE ON episodes BEGIN
  DELETE FROM episodes_fts WHERE episode_id = old.id;
  INSERT INTO episodes_fts(series_id, episode_id, episode_number, season, title, content_html, meta)
  VALUES (new.series_id, new.id, new.number, new.season, new.title, new.content_html, new.meta);
END;
```

## Phase 5 — Comments + Federación Mastodon (T5.1–T5.7) — CERRADA (2026-12-17)

**Implementación**
- T5.1: `src/content/comment_repo.rs` (CommentFilter, list, count_pending, reply, create_from_activitypub).
- T5.2: Handler público `POST /{series_slug}/{identifier}/comments/` en `src/public/handlers.rs` (form, validación, ip_hash sha256, rate-limit ≥10/h, pending, evento CommentCreated). Handlers admin en `src/api/comments.rs` + rutas en `src/api.rs::admin_routes`.
- T5.3: Bus de eventos `src/events/{mod,comment}.rs` (Event::CommentCreated, CommentApproved, CommentSpammed).
- T5.4: `src/integrations/mastodon.rs` (federate_comment_to_mastodon vía API REST Mastodon).
- T5.5: `src/public/inbox.rs` (parsea Create/Note, deduplica).
- T5.7: Hilo solo Approved en `templates/episode.html` y `templates/series.html` (intro).

**Verificación**
- `cargo fmt --check` OK, `cargo clippy --all-targets -- -D warnings` limpio, `cargo test --no-fail-fast`: **41 targets · 754 passed / 0 failed**.
- Auditoría `@rust-reviewer` del slice T5.1–T5.4: APROBADO, 0 bloqueantes.

**Deuda registrada**
- Firma HTTP ActivityPub (inbox) pendiente.
- `CommentsDashboard` (admin-ui) aún no existe.
- Federación vía REST no ActivityPub directa.
- Rate-limit sin IP real detrás de proxy mal configurado.
```

#### 1.3 Estructura `episodes.meta` JSONB

```

## Phase 5 — Comments + Federación Mastodon (T5.1–T5.7) — CERRADA (2026-12-17)

**Implementación**
- T5.1: `src/content/comment_repo.rs` (CommentFilter, list, count_pending, reply, create_from_activitypub).
- T5.2: Handler público `POST /{series_slug}/{identifier}/comments/` en `src/public/handlers.rs` (form, validación, ip_hash sha256, rate-limit ≥10/h, pending, evento CommentCreated). Handlers admin en `src/api/comments.rs` + rutas en `src/api.rs::admin_routes`.
- T5.3: Bus de eventos `src/events/{mod,comment}.rs` (Event::CommentCreated, CommentApproved, CommentSpammed).
- T5.4: `src/integrations/mastodon.rs` (federate_comment_to_mastodon vía API REST Mastodon).
- T5.5: `src/public/inbox.rs` (parsea Create/Note, deduplica).
- T5.7: Hilo solo Approved en `templates/episode.html` y `templates/series.html` (intro).

**Verificación**
- `cargo fmt --check` OK, `cargo clippy --all-targets -- -D warnings` limpio, `cargo test --no-fail-fast`: **41 targets · 754 passed / 0 failed**.
- Auditoría `@rust-reviewer` del slice T5.1–T5.4: APROBADO, 0 bloqueantes.

**Deuda registrada**
- Firma HTTP ActivityPub (inbox) pendiente.
- `CommentsDashboard` (admin-ui) aún no existe.
- Federación vía REST no ActivityPub directa.
- Rate-limit sin IP real detrás de proxy mal configurado.
```json
{
  "audio": { "url": "string", "duration": "integer(seconds)", "guid": "string", "size_bytes": "integer", "mime": "string" },
  "video": { "url": "string", "platform": "youtube|peertube|direct", "embed_id": "string", "duration": "integer" },
  "software": { "repo_url": "string", "license": "string", "category": "string", "stars": "integer", "language": "string" },
  "gist_id": "string",
  "toc": [{"level": "integer", "title": "string", "id": "string"}],
  "custom": { "clave": "valor" }
}
-- Claves presentes según series.type:
-- podcast → audio obligatorio
-- show → video obligatorio
-- post (tutorial/software) → software y/o gist_id
-- post (blog) → suele ir vacío
```

## Phase 5 — Comments + Federación Mastodon (T5.1–T5.7) — CERRADA (2026-12-17)

**Implementación**
- T5.1: `src/content/comment_repo.rs` (CommentFilter, list, count_pending, reply, create_from_activitypub).
- T5.2: Handler público `POST /{series_slug}/{identifier}/comments/` en `src/public/handlers.rs` (form, validación, ip_hash sha256, rate-limit ≥10/h, pending, evento CommentCreated). Handlers admin en `src/api/comments.rs` + rutas en `src/api.rs::admin_routes`.
- T5.3: Bus de eventos `src/events/{mod,comment}.rs` (Event::CommentCreated, CommentApproved, CommentSpammed).
- T5.4: `src/integrations/mastodon.rs` (federate_comment_to_mastodon vía API REST Mastodon).
- T5.5: `src/public/inbox.rs` (parsea Create/Note, deduplica).
- T5.7: Hilo solo Approved en `templates/episode.html` y `templates/series.html` (intro).

**Verificación**
- `cargo fmt --check` OK, `cargo clippy --all-targets -- -D warnings` limpio, `cargo test --no-fail-fast`: **41 targets · 754 passed / 0 failed**.
- Auditoría `@rust-reviewer` del slice T5.1–T5.4: APROBADO, 0 bloqueantes.

**Deuda registrada**
- Firma HTTP ActivityPub (inbox) pendiente.
- `CommentsDashboard` (admin-ui) aún no existe.
- Federación vía REST no ActivityPub directa.
- Rate-limit sin IP real detrás de proxy mal configurado.
```

### 2. Migración de Datos (SQLx migration única, transaccional)

#### 2.1 Mapeo de `posts.post_type` → nuevas tablas

| post_type actual | Acción migración |
|---|---|
| `post` (blog genérico) | Crear serie `type='post'`, slug=`blog` (o `blog-<año>` si se quiere por año). Cada post → episode con `season = EXTRACT(YEAR FROM published_at)`, `number = ROW_NUMBER() OVER (PARTITION BY series_id ORDER BY published_at)`. |
| `tutorial` | Agrupar por `tutorial_id` (FK actual). Cada grupo → serie `type='post'` o `'show'` (según contenido principal). Episodios: `season=1`, `number = tutorial_order`. |
| `podcast_episode` | Agrupar por `podcast_id`. Cada grupo → serie `type='podcast'`. Episodios: `season = podcast_season`, `number = ROW_NUMBER() OVER (PARTITION BY series_id ORDER BY podcast_episode_number)`. Meta ← `podcast_episodes` tabla. |
| `software_profile` | Crear serie `type='post'`, slug=`aplicaciones`. Cada ficha → episode `season=1`, `number = ROW_NUMBER() ORDER BY title`. Meta ← `software_profiles` tabla. |
| `page` | Insertar en `pages` (slug, title, content_md/html, SEO). |
| `redirect` | Mantener en `redirects`; añadir `series_id` donde aplique (patrón `/serie/...`). |
| `podcast` (serie contenedora) | **Eliminar**: la serie *es* el contenedor. Si tiene `description` → `series.description`. |

#### 2.2 Pasos de migración (orden)

1. `CREATE TABLE series, episodes, pages, comments;`
2. `CREATE VIRTUAL TABLE episodes_fts + triggers;`
3. `ALTER TABLE redirects ADD COLUMN series_id, pattern;`
4. **Migrar series** (INSERT INTO series SELECT ... FROM posts GROUP BY tutorial_id/podcast_id/...).
5. **Migrar episodios** (INSERT INTO episodes SELECT ... FROM posts JOIN series_mapping ...).
   - `number`: `ROW_NUMBER() OVER (PARTITION BY series_id ORDER BY published_at)` (SQLite 3.25+ soporta window functions).
   - `season`: CASE por tipo (blog→año, podcast→podcast_season, tutorial→1, software→1).
   - `meta`: `json_object(...)` fusionando columnas de `posts` + `podcast_episodes` + `software_profiles`.
6. **Migrar pages** (INSERT INTO pages SELECT ... FROM posts WHERE post_type='page').
7. **Migrar redirects** (UPDATE redirects SET series_id = ... WHERE pattern LIKE '/serie/%').
8. `DROP TABLE podcast_episodes, software_profiles, posts;`
9. `ANALYZE;`

#### 2.3 Rollback (DOWN migration)

- Recrear tablas antiguas (`posts`, `podcast_episodes`, `software_profiles`).
- Migrar datos inverso (series → posts con post_type discriminador).
- Dropear tablas nuevas.

- [ ] **Paso 1:** Aplicar migración UP transaccional y verificar conteos/integridad (§2.2)
- [ ] **Paso 2:** Verificar rollback DOWN restaura el modelo antiguo (§2.3)

### 3. Cambios en Rust (Backend)

**Archivos:**
- Crear: `src/models/{series,episode,page,comment,meta}.rs`
- Crear: `src/repositories/{series,episode,page,comment,redirect}_repo.rs`
- Crear: `src/handlers/public/{series,episode,page,search,contact,sitemap,feed}.rs`
- Crear: `src/handlers/admin/{series,episodes,pages,comments,redirects,settings}.rs`
- Crear: `src/middleware/redirect.rs`
- Crear: `src/utils/{episode_number,markdown,json_ld,mastodon}.rs`
- Crear: `src/events/comment.rs`

#### 3.1 Modelos (`src/models/`)

- `Series`, `Episode`, `Page`, `Comment` structs + `SeriesType` enum.
- `EpisodeMeta` struct (serde) para `meta` JSONB con helpers `audio()`, `video()`, `software()`.
- `SeriesWithEpisodes`, `EpisodeWithSeries` para queries join.
- `CommentThread` (recursivo) para vistas anidadas.

#### 3.2 Repositorios (`src/repositories/`)

- `SeriesRepo`: CRUD + `list_by_type()`, `find_by_slug()`, `get_with_episodes()`.
- `EpisodeRepo`: CRUD + `find_by_series_number()`, `find_by_series_slug()`, `list_by_series()`, `search_fts(query, offset, limit) -> Paginated<EpisodeWithSeries>`.
- `PageRepo`: CRUD + `find_by_slug()`.
- `CommentRepo`: `list_by_episode()`, `get_thread()`, `create()`, `update_status()`, `count_pending()`.
- `RedirectRepo`: `find_by_path(path) -> Option<Redirect>` (considera `series_id` + `pattern`).

#### 3.3 Handlers Públicos SSR (`src/handlers/public/`)

- `series_list(type?) → Html`: lista series publicadas por tipo.
- `series_detail(slug) → Html`: muestra `series.intro_content_html` + lista episodios (paginado, filtro season).
- `episode_detail(series_slug, episode_slug_or_number) → Html`: render completo con JSON-LD, comentarios aprobados, formulario comentario.
- `page_detail(slug) → Html`: páginas estáticas (contacto, about).
- `search(q) → Html`: `EpisodeRepo::search_fts()` + highlight.
- `sitemap_index(), sitemap_series(slug), feeds_rss/atom/podcast`: regeneran usando nuevas tablas.
- `contact_get() → Html`: template `contact.html.j2`.
- `contact_post() → Redirect`: valida honeypot + rate-limit (memoria/Redis), envía vía webhook (config `contact_webhook_url`) **o** SMTP (`settings` table). Responde HTMX/JSON según `Accept`.

#### 3.4 Handlers Admin SPA (`src/handlers/admin/`)

**API REST (JSON) bajo `/api/admin/`**:

- `Series`: `GET/POST /series`, `GET/PUT/DELETE /series/:id`, `POST /series/:id/reorder`.
- `Episodes`: `GET/POST /series/:series_id/episodes`, `GET/PUT/DELETE /episodes/:id`, `POST /episodes/:id/publish`, `POST /episodes/reorder`.
- `Pages`: CRUD `/pages`.
- `Comments`: `GET /comments?status=pending&episode_id=`, `PUT /comments/:id/approve`, `PUT /comments/:id/spam`, `DELETE /comments/:id`, `POST /comments/:id/reply`.
- `Redirects`: CRUD `/redirects` (incluye `series_id`, `pattern`).
- `Settings`: `GET/PUT /settings` (incluye `contact_webhook_url`, `smtp_*`, `mastodon_*`).

#### 3.5 Middleware & Utils

- `RedirectMiddleware`: busca en `redirects` (global + `series_id` del path) **antes** de 404. Soporta `pattern` con placeholders `{number}`, `{slug}`.
- `SlugOrNumberExtractor`: en `episode_detail`, acepta `/episodio/42/` **o** `/episodio/mi-slug/`.
- `EpisodeNumberGenerator`: transacción `SELECT MAX(number)+1 FROM episodes WHERE series_id=? FOR UPDATE` (write_pool).
- `MarkdownPipeline`: reutiliza `comrak + syntect + ammonia + gist + TOC` → `content_html`, `toc`, `excerpt`.
- `JsonLdGenerator`: por `series.type` → `BlogPosting`, `PodcastEpisode`, `VideoObject`, `SoftwareApplication`.

#### 3.6 Eventos / Federación (Mastodon)

- `Event::CommentCreated { episode_id, comment_id }` → handler `federate_comment_to_mastodon()`.
- Inbox handler: `Create/Note` → `CommentRepo::create_from_activitypub()`.

- [ ] **Paso 1:** Crear modelos y repositorios (§3.1, §3.2) en RED/GREEN con tests de §7.2
- [ ] **Paso 2:** Crear handlers públicos SSR (§3.3) y admin API (§3.4)
- [ ] **Paso 3:** Crear middleware/utils y eventos Mastodon (§3.5, §3.6)

### 4. Admin UI (React 19 + Ant Design v6)

**Archivos:**
- Crear: `admin-ui/src/pages/{SeriesList,SeriesDetail,EpisodesList,EpisodeEditor,PagesList,PageEditor,CommentsDashboard,RedirectsList,Settings}.tsx`
- Crear: `admin-ui/src/components/{SeriesTypeSelector,EpisodeMetaForm,SeasonEpisodeTable,CommentThread,RedirectPatternBuilder,MarkdownEditor}.tsx`
- Crear: `admin-ui/src/api/{series,episodes,pages,comments,redirects,settings}.ts`
- Crear: `admin-ui/src/hooks/useSeries, useEpisodes, useComments.ts`

#### 4.1 Rutas (SPA bajo `/admin`)

```

## Phase 5 — Comments + Federación Mastodon (T5.1–T5.7) — CERRADA (2026-12-17)

**Implementación**
- T5.1: `src/content/comment_repo.rs` (CommentFilter, list, count_pending, reply, create_from_activitypub).
- T5.2: Handler público `POST /{series_slug}/{identifier}/comments/` en `src/public/handlers.rs` (form, validación, ip_hash sha256, rate-limit ≥10/h, pending, evento CommentCreated). Handlers admin en `src/api/comments.rs` + rutas en `src/api.rs::admin_routes`.
- T5.3: Bus de eventos `src/events/{mod,comment}.rs` (Event::CommentCreated, CommentApproved, CommentSpammed).
- T5.4: `src/integrations/mastodon.rs` (federate_comment_to_mastodon vía API REST Mastodon).
- T5.5: `src/public/inbox.rs` (parsea Create/Note, deduplica).
- T5.7: Hilo solo Approved en `templates/episode.html` y `templates/series.html` (intro).

**Verificación**
- `cargo fmt --check` OK, `cargo clippy --all-targets -- -D warnings` limpio, `cargo test --no-fail-fast`: **41 targets · 754 passed / 0 failed**.
- Auditoría `@rust-reviewer` del slice T5.1–T5.4: APROBADO, 0 bloqueantes.

**Deuda registrada**
- Firma HTTP ActivityPub (inbox) pendiente.
- `CommentsDashboard` (admin-ui) aún no existe.
- Federación vía REST no ActivityPub directa.
- Rate-limit sin IP real detrás de proxy mal configurado.
```
/admin/series                    → SeriesList (tabla, filtros type/status, crear)
/admin/series/:id                → SeriesDetail (tabs: General, Intro/Post, Episodios, SEO, Comentarios)
/admin/series/:id/episodes       → EpisodesList (tabla con number, season, slug, title, status, actions)
/admin/episodes/:id              → EpisodeEditor (Markdown editor + meta tabs según series.type)
/admin/pages                     → PagesList + PageEditor
/comments                        → CommentsDashboard (filtros global, pending first)
/admin/redirects                 → RedirectsList + Editor (pattern builder)
/admin/settings                  → SettingsForm (contact_webhook, smtp, mastodon, etc.)
```

## Phase 5 — Comments + Federación Mastodon (T5.1–T5.7) — CERRADA (2026-12-17)

**Implementación**
- T5.1: `src/content/comment_repo.rs` (CommentFilter, list, count_pending, reply, create_from_activitypub).
- T5.2: Handler público `POST /{series_slug}/{identifier}/comments/` en `src/public/handlers.rs` (form, validación, ip_hash sha256, rate-limit ≥10/h, pending, evento CommentCreated). Handlers admin en `src/api/comments.rs` + rutas en `src/api.rs::admin_routes`.
- T5.3: Bus de eventos `src/events/{mod,comment}.rs` (Event::CommentCreated, CommentApproved, CommentSpammed).
- T5.4: `src/integrations/mastodon.rs` (federate_comment_to_mastodon vía API REST Mastodon).
- T5.5: `src/public/inbox.rs` (parsea Create/Note, deduplica).
- T5.7: Hilo solo Approved en `templates/episode.html` y `templates/series.html` (intro).

**Verificación**
- `cargo fmt --check` OK, `cargo clippy --all-targets -- -D warnings` limpio, `cargo test --no-fail-fast`: **41 targets · 754 passed / 0 failed**.
- Auditoría `@rust-reviewer` del slice T5.1–T5.4: APROBADO, 0 bloqueantes.

**Deuda registrada**
- Firma HTTP ActivityPub (inbox) pendiente.
- `CommentsDashboard` (admin-ui) aún no existe.
- Federación vía REST no ActivityPub directa.
- Rate-limit sin IP real detrás de proxy mal configurado.
```

#### 4.2 Componentes clave

- `SeriesTypeSelector`: radio `post|podcast|show` → cambia campos meta visibles.
- `EpisodeMetaForm`: formulario dinámico renderizado desde `EpisodeMeta` schema (JSON Schema → Ant Design Form).
- `MarkdownEditor`: `textarea` + preview toggle + toolbar (igual que actual).
- `SeasonEpisodeTable`: agrupado por season, drag-drop reorder `sort_order`, inline status toggle.
- `CommentThread`: vista árbol con actions (approve/spam/reply/delete).
- `RedirectPatternBuilder`: ayuda visual para `{number}`, `{slug}`, `{season}`.

#### 4.3 Responsive

- `< 768px`: `Drawer` para formularios, `List` en vez de `Table`.
- `≥ 768px`: `Sider` + `Content` layout actual.

- [ ] **Paso 1:** Crear páginas, componentes, api y hooks (§4.1, §4.2)
- [ ] **Paso 2:** Adaptar responsive Drawer/Sider (§4.3) y validar con `npx tsc --noEmit` + tests

### 5. Página de Contacto (Opción A - Simple)

#### 5.1 Backend

- `GET /contacto/` → `PageRepo::find_by_slug('contacto')` **o** template dedicado `contact.html.j2`.
- `POST /contacto/`:
  - Valida: `name`, `email`, `subject`, `message`, `honeypot` (campo oculto `website`).
  - Rate-limit: 5 req/hora por IP hash (memoria `DashMap` + TTL).
  - Envío:
    - Si `settings.contact_webhook_url` → `POST JSON {name,email,subject,message,ip_hash}`.
    - Si `settings.smtp_host` → `lettre` email a `settings.contact_email_to`.
  - Respuesta: `HX-Redirect: /contacto/?sent=1` (HTMX) o `200 {ok:true}` (fetch).

#### 5.2 Frontend (SSR template)

- `templates/contact.html.j2`: hereda `base.html`, formulario nativo (`<form hx-post="/contacto/" hx-target="#form-result">`).
- Toast/alert HTMX para éxito/error.
- Sin JS obligatorio (progressive enhancement).

- [ ] **Paso 1:** Implementar `contact_get`/`contact_post` con honeypot, rate-limit y webhook/SMTP; test `tests/contact_handler.rs`

### 6. Rutas Públicas & SEO (Inmutables)

| Patrón | Handler | Notas |
|---|---|---|
| `/` | `public::index` | Últimos episodios cross-series (limit 10) |
| `/blog/` | `series_detail(slug='blog')` | Serie tipo post, season=año |
| `/blog/<slug>/` | `episode_detail(series_slug='blog', episode_slug)` | Post individual |
| `/podcast/<series_slug>/` | `series_detail` | Lista episodios con player |
| `/podcast/<series_slug>/episodio/<number>/` | `episode_detail` | Number-based URL |
| `/<series_slug>/episodio/<slug>/` | `episode_detail` | Tutorial/show slug-based |
| `/<page_slug>/` | `page_detail` | Contacto, about, etc. |
| `/buscar/?q=` | `search` | FTS5 unificado |
| `/sitemap.xml` | `sitemap_index` | Indexa series, episodios, pages |
| `/feed.xml` | `rss_feed` | Últimos 20 episodios |
| `/podcast/<series_slug>.xml` | `podcast_feed` | iTunes compatible |
| `/mcp` | `mcp_http` | Existente |
| `/admin/*` | SPA + API | Pocket ID OIDC |

**RedirectMiddleware** orden:

1. `redirects` con `series_id` match del path actual.
2. `redirects` globales (`series_id IS NULL`).
3. Normalización trailing slash (301).
4. 404 → `page_detail('404')` si existe.

### 7. Tests (TDD - Red/Green/Refactor)

#### 7.1 Caracterización (antes de migrar)

- `tests/legacy_posts.rs`: snapshot de queries actuales (7 post_types, FTS, redirects).
- `tests/legacy_admin_api.rs`: endpoints admin actuales.

#### 7.2 Nuevos tests (fallan primero - RED)

- `tests/series_repo.rs`: CRUD, list_by_type, slug unique.
- `tests/episode_repo.rs`: CRUD, number auto-increment, slug unique per series, FTS search.
- `tests/episode_numbering.rs`: `number` global no resetea por season, concurrencia.
- `tests/comment_repo.rs`: thread, status transitions, mastodon fields.
- `tests/page_repo.rs`: CRUD, slug global unique.
- `tests/redirect_middleware.rs`: series-specific patterns, priority.
- `tests/contact_handler.rs`: honeypot, rate-limit, webhook/SMTP.
- `tests/migration.rs`: aplica migración UP → verifica conteos/integridad → DOWN → verifica restauración.
- `tests/json_ld.rs`: cada series.type genera schema.org correcto.
- `tests/sitemap_feeds.rs`: estructura XML válida, incluye todo.

#### 7.3 Frontend tests (vitest + @testing-library/react)

- `SeriesList`, `EpisodeEditor`, `CommentThread`, `RedirectPatternBuilder` render + interactions.
- Form validation `EpisodeMetaForm` por tipo.

#### 7.4 E2E (playwright - opcional)

- Flujo: crear serie → crear 3 episodios → publicar → verificar SSR + JSON-LD + search + comments.

### 8. Configuración (Settings Table - Hot Reload)

Nuevas claves en `settings`:

- `contact_webhook_url` (string)
- `contact_email_to` (string)
- `smtp_host`, `smtp_port`, `smtp_user`, `smtp_pass`, `smtp_from`
- `mastodon_instance`, `mastodon_access_token` (para federación comentarios)
- `default_series_type` (`post`)
- `episodes_per_page` (20)

### 9. Archivos a Crear/Modificar (Resumen)

#### Migraciones

- `migrations/20261216000000_series_episodes_refactor.up.sql` (+ `.down.sql`)

#### Rust

- `src/models/{series,episode,page,comment,meta}.rs`
- `src/repositories/{series,episode,page,comment,redirect}_repo.rs`
- `src/handlers/public/{series,episode,page,search,contact,sitemap,feed}.rs`
- `src/handlers/admin/{series,episodes,pages,comments,redirects,settings}.rs`
- `src/middleware/redirect.rs`
- `src/utils/{episode_number,markdown,json_ld,mastodon}.rs`
- `src/events/comment.rs`

#### Templates (MiniJinja)

- `templates/series.html.j2`, `templates/episode.html.j2`, `templates/contact.html.j2`
- Actualizar `base.html`, `index.html`, `search.html`, `sitemap.xml.j2`, feeds.

#### Admin UI (React)

- `admin-ui/src/pages/{SeriesList,SeriesDetail,EpisodesList,EpisodeEditor,PagesList,PageEditor,CommentsDashboard,RedirectsList,Settings}.tsx`
- `admin-ui/src/components/{SeriesTypeSelector,EpisodeMetaForm,SeasonEpisodeTable,CommentThread,RedirectPatternBuilder,MarkdownEditor}.tsx`
- `admin-ui/src/api/{series,episodes,pages,comments,redirects,settings}.ts`
- `admin-ui/src/hooks/useSeries, useEpisodes, useComments.ts`

#### Tests

- `tests/{legacy_posts,legacy_admin_api,series_repo,episode_repo,episode_numbering,comment_repo,page_repo,redirect_middleware,contact_handler,migration,json_ld,sitemap_feeds}.rs`
- `admin-ui/src/**/*.test.tsx`

#### Documentación

- `docs/series-episodes-model.md` (arquitectura, meta JSON, rutas, migración)
- `docs/comments-federation.md`
- `docs/contact-page.md`

### 10. Orden de Ejecución (TDD por módulo)

1. **Migración + Modelos + Repos** → tests `migration`, `series_repo`, `episode_repo`, `episode_numbering`.
2. **FTS5 + Search** → test `search_fts`.
3. **Handlers públicos SSR (series, episodes, pages)** → tests integración.
4. **Redirects middleware** → test `redirect_middleware`.
5. **Comentarios + Federación** → tests `comment_repo`, evento Mastodon.
6. **Contacto** → test `contact_handler`.
7. **Sitemap/Feeds/JSON-LD** → tests `sitemap_feeds`, `json_ld`.
8. **Admin API** → tests `admin_api`.
9. **Admin UI** → tests componentes + E2E manual.
10. **Limpieza + Clippy + Fmt + Test suite completa**.

- [ ] **Paso 1:** Ejecutar en orden 1–10, verificando la suite de tests de cada módulo antes de avanzar

### 11. Criterios de Aceptación (Definition of Done)

- [ ] Migración UP/DOWN idempotente y probada.
- [ ] Todos los tests Rust `cargo test` pasan (0 warnings clippy).
- [ ] `cargo fmt --check` pasa.
- [ ] Admin UI `npm run build` + `npx tsc --noEmit` + `npm test` pasan.
- [ ] Binario `cargo build --release` arranca y sirve:
  - `/` → index con últimos episodios
  - `/blog/`, `/blog/post-slug/` → SSR correcto
  - `/podcast/atareao/episodio/42/` → number-based
  - `/docker/episodio/01-intro/` → slug-based
  - `/contacto/` GET/POST → webhook/SMTP
  - `/buscar/?q=docker` → FTS resultados
  - `/sitemap.xml`, `/feed.xml`, `/podcast/atareao.xml` → válidos
  - `/admin` → SPA carga, CRUD series/episodios/comentarios/redirects/settings
- [ ] Comentarios: aprobar/spam/responder en admin → federación Mastodon (si configurado).
- [ ] Redirects: pattern `{number}` → `{slug}` funciona por serie.
- [ ] Documentación `docs/` actualizada.

### 12. Riesgos y Mitigación

| Riesgo | Probabilidad | Impacto | Mitigación |
|---|---|---|---|
| Window functions `ROW_NUMBER()` no soportados en SQLite antiguo | Baja | Alto | SQLite 3.25+ (2018) requerido; CI usa 3.45+. Verificar `sqlite3 --version` en deploy. |
| Migración datos `meta` JSONB pérdida info | Media | Alto | Tests `migration.rs` comparan campos clave pre/post. Backup BD antes. |
| Número episodio concurrencia (dos admin crean a la vez) | Media | Medio | Transacción `SELECT MAX+1 FOR UPDATE` en `write_pool` (serializado). |
| FTS5 `content_html` grande → índice lento | Baja | Medio | `content_html` en FTS sin `detail=none`; paginación 20. Monitor `sqlite3_analyzer`. |
| Admin UI re-renders excesivos (Ant Design Table grande) | Media | Bajo | `virtualized` list, `React.memo`, pagination server-side. |
| Pocket ID OIDC cookie `skribo_session` rota tras migración | Baja | Alto | `settings` no toca auth; `reset-auth` subcommand sigue funcionando. |

### 13. Referencias Cruzadas

- Issue GitHub: `#<número>` (crear al aprobar plan)
- ADR: `docs/adr/001-series-episodes-model.md`
- GLOSSARY: actualizar `Series`, `Episode`, `Season`, `EpisodeMeta`, `PostIntro`.
- `PLAN-001.md` → archivar como `PLAN-001-ARCHIVED.md` al completar.

---

## Estado de Ejecución (actualizado 2026-12-17)

### Phase 0 — Caracterización legacy ✅ CERRADA
- `tests/legacy_posts.rs` → 23/23 GREEN
- `tests/legacy_admin_api.rs` → 18/18 GREEN
- Baseline verde antes de tocar el esquema.

### Phase 1 — Migración + Modelos + Repos (en curso)
- **T1.1–T1.4 Migración: ✅ HECHO/GREEN**
  - `migrations/20261216000000_series_episodes_refactor.{up,down}.sql`
  - `tests/migration.rs` → 3/3 GREEN (basic schema, blog year/season, software→aplicaciones)
- **T1.5–T1.9 Modelos: 🟡 en ejecución (subagente A)**
  - `src/models/{series,episode,meta,page,comment}.rs` creados pero HUÉRFANOS (sin `mod.rs` ni `pub mod models` en `lib.rs`) → se está cableando el módulo y alineando tipos al spec `database.md`.
  - Desajustes detectados: `episodes_fts` no coincidía con el DDL del spec; `comments` debe usar `episode_id i64` + campos Mastodon; `page.rs` y `series.rs` con duplicados.
- **T1.10–T1.21 Repos: ❌ PENDIENTE (subagente B)**
  - Tests reales de repos contra DB (no contra rutas admin inexistentes).
  - Implementar `SeriesRepo`, `EpisodeRepo` (incl. `search_fts`, `next_number`), `PageRepo`, `CommentRepo` (CTE recursivo), `RedirectRepo` (resolución de patrones).

### Siguiente
Completar Phase 1 entera (modelos alineados + repos GREEN), sin regresiones en `legacy_posts`/`legacy_admin_api`/`migration`. Luego Phase 2 (FTS5 search + handler).

---

## Estado de Ejecución — Phase 1 CERRADA (2026-12-17)

- ✅ Phase 0: `legacy_posts` 23/23, `legacy_admin_api` 16/16 (+2 ignorados).
- ✅ Phase 1 COMPLETA:
  - Migración UP/DOWN + `tests/migration.rs` 3/3.
  - Modelos `series/episode/meta/page/comment` cableados.
  - Repos: Series (6/6), Episode (6/6, incl. FTS + next_number), Page (6/6), Comment (5/5, CTE recursivo), Redirect (9/9, resolución de patrones).
  - `episode_numbering` 5/5. `cargo clippy -- -D warnings` limpio.
- Corrección: 3 tests de `legacy_admin_api` eran espurios (endpoints inexistentes); alineados/ignorados con evidencia.
- Pendiente: Phase 2 (FTS5 + Search Handler) en adelante.

---

## Phase 1 — Endurecimiento post-auditoría (2026-12-17)

Auditoría `@rust-reviewer` sobre el diff Phase 0+1 → 5 blockers + should-fix. Resueltos:
- Migración: patrón solo episódico (#1), DOWN restaura redirects (#2), idempotencia re-ejecutable (#3), spec alineada (#11).
- Episode repo: `search_fts` preserva `meta` (#4); #5 timestamps = falso positivo (confirmado por test).
- Redirect repo: prioridad por serie de la petición (#7), tokens sin resolver → None (#6), validación estricta de `to_path` (#10).
- Comment repo: reply cross-episode rechazado (#8), guard de ciclos (#9), validación de campos (#G).
- Limpieza: `eprintln!` DEBUG fuera (#13).

Estado: `fmt` limpio · `clippy -D warnings` limpio · suite completa GREEN.
Recuentos: migration 6, series_repo 6, episode_repo 7, episode_numbering 5, page_repo 6, comment_repo 10, redirect_repo 11, legacy_posts 23, legacy_admin_api 16 (+2 ignorados).

---

## Phase 2 — FTS5 + Search Handler CERRADA (2026-12-17)

- `Paginated<T>` (`src/models/pagination.rs`, re-exportado). `search_fts` → `Paginated<EpisodeWithSeries>`.
- `tests/search_fts.rs` 5/5 (triggers, unificados, paginación). `search_page` SSR reescrito + `templates/search.html` con highlight y paginación. `tests/search_page.rs` 3/3.
- `public_ssr_seo_test` 35/35 · `fmt` limpio · `clippy -D warnings` limpio · suite completa (37 targets) GREEN.
- Siguiente: Phase 3 (Series/Episode/Page SSR + home + sitemaps + feeds + JSON-LD).

## Phase 3 — Public SSR Handlers (T3.1–T3.7) — CERRADA EN VERDE (2026-12-17)

Spec de referencia: `openspec/changes/series-episodes-refactor/specs/public_handlers.md` (Contracts + Scenarios BDD).
Fases previas: Fase 0 (caracterización legacy), Fase 1 (migración + modelos + 5 repos) y Fase 2 (FTS5 unificado + handler SSR `/search/`) CERRADAS en GREEN.

### Tareas del slice actual (TDD)

- [x] **T3.1** `series_detail` — intro de la serie + lista de episodios paginada (20/página, agrupada por temporada).
- [x] **T3.2** `episode_detail` — resolución por slug O por número; contenido + comentarios + formulario.
- [x] **T3.3** `templates/series.html` — intro + lista de episodios agrupada por temporada.
- [x] **T3.4** `templates/episode.html` — contenido, player de audio/vídeo si `meta`, comentarios y formulario.
- [x] **T3.5** `page_detail` — páginas estáticas por slug, 404 si no existe.
- [x] **T3.7** Tests de integración por handler (`tests/public_series_episode.rs`, 17 tests).

### Dependencias

- Repos de Fase 1: `EpisodeRepo`, `SeriesRepo`, `PageRepo`, `CommentRepo`; `Paginated<T>` (Fase 2).
- Helper `episode_public_url` (Fase 2) como única fuente de verdad del mapeo de URLs.

### Decisión: esquema de URLs (2026-12-17, usuario)

Esquema **homogéneo** para todos los tipos de serie (post/blog, podcast, show/tutorial); prevalece sobre las URLs concretas de los escenarios originales de la spec:

- Serie: `/<serie>/`
- Página: `/<slug>/`
- Episodio: `/<serie>/<n>/` y `/<serie>/<slug>/` — ambas formas resuelven al MISMO episodio.

Reglas derivadas:
- Se elimina el segmento `/episodio/` y todo prefijo por tipo (`/podcast/...` incluido): `episode_public_url` queda como una única fórmula `/<serie>/<identificador>/` (canónico: slug si existe, si no número).
- Segmento único, por orden: **serie → página → tabla `redirects` → 404**.
- Identificador de episodio: precedencia número, luego slug.
- Slugs reservados excluidos de la resolución genérica: `page`, `post`, `note`, `tutorial`, `podcast`, `software`, `category`, `tag`, `series`, `search`, `static`, `media`, `admin`, `mcp`, `api`, feeds/sitemaps.
- Las rutas genéricas `/{slug}/` y `/{serie}/{identificador}/` van a nivel raíz: se registran AL FINAL del router.
- Las URLs legacy cambian de forma: la preservación SEO descansa en la tabla `redirects` + middleware 301. Las rutas/handlers legacy NO se borran en esta fase.
- Las plantillas embebidas pasan de 10 a 12 (`series.html`, `episode.html`); el subconjunto seleccionable por `posts.template_name` (`SELECTABLE_DETAIL_TEMPLATES`) NO cambia.

### Desviación registrada

- El generador JSON-LD vive en `src/json_ld.rs` (módulo plano, convención del repo junto a `css.rs`/`media.rs`/`markdown.rs`), NO en `src/utils/json_ld.rs` como decía el plan original: el repo no tiene carpeta `utils/`.

### Fuera de alcance de este slice

- T3.8–T3.15 (home cross-series, sitemaps, feeds RSS/Atom/podcast, y el resto de integraciones JSON-LD).

### Verificación de cierre (2026-12-17)

Evidencia CLI medida por el director del proyecto sobre el slice completo:

- `cargo fmt --check` → limpio.
- `cargo clippy -- -D warnings` (lib + bin) → limpio, sin warnings.
- `cargo test` → 38 targets + doc-tests, **730 passed / 0 failed**; los 2 `ignored` de `tests/legacy_admin_api.rs` son preexistentes.
- Target nuevo `tests/public_series_episode.rs`: **30 tests** (handler SSR, resolución slug/número, redirects 1 y 2 segmentos, cadena serie→página→redirects→404, no publicado, overflow/0/negativos, `/health/`, slug reservado, colisión serie>página, rutas legacy, JSON-LD válido por tipo, saneado de `seo_json_ld` manual con `</script>` en serie, episodio y página).
- `src/public/urls.rs`: tests unitarios del contrato del helper (`/<serie>/<slug>/` y fallback a número con slug vacío).

Auditoría `@rust-reviewer` sobre el slice: 1 bloqueante y 3 importantes, **todos corregidos** antes del commit:
1. El resolver de episodio (2 segmentos) omitía `redirects` antes del 404 → helper compartido `try_redirect` usado por ambos resolvers.
2. XSS almacenado: `seo_json_ld` manual se inyectaba con `| safe` sin sanear (serie, episodio y página) → `json_ld::sanitize_json_ld` en los tres caminos, con tests de ruptura de `</script>`.
3. Regresión de router: `/health/` caía en el catch-all genérico y respondía 404 → alias `/health/` + exención de normalización, con test.
4. Layering: `episode_public_url` movido a `src/public/urls.rs` como fuente única (se eliminó la copia de `handlers.rs` y el parámetro muerto `_series_type`).

### Deuda registrada (no bloqueante, fuera del commit de Fase 3)

- **Fallback robusto de rutas**: la resolución serie/página/episodio vive hoy en rutas catch-all registradas al final del router (`/{slug}/`, `/{serie}/{identificador}/`). Alternativa más robusta: moverla al `public_fallback`, donde ya se consultan `redirects` antes del 404, eliminando el riesgo de sombreado de rutas sensibles.
- **Higiene de tests**: `cargo clippy --all-targets -- -D warnings` falla por warnings PREEXISTENTES (no de Fase 3) en `tests/episode_numbering.rs` (imports sin usar), `tests/search_page.rs:77` (`useless_format`) y `tests/legacy_posts.rs` (21 imports/variables sin usar). Va en un commit aparte de tipo `✅ test:`.
- **Doble escapado JSON-LD**: `src/public/seo.rs` (legacy, posts) y `src/json_ld.rs::sanitize_json_ld` (nuevo, series/episodes) implementan escapados equivalentes para el vector `</script>`; el legacy además escapa `U+2028`/`U+2029`. Unificar cuando se retire el modelo legacy.
- **Layering restante**: `src/json_ld.rs` (módulo raíz) importa `crate::public::urls`; aceptable ahora, pero la ubicación más coherente sería `src/public/json_ld.rs`, junto al legacy `src/public/seo.rs`. No cambiar la firma de `generate_json_ld(series, episode)` sin actualizar la spec.

### Siguiente

- T3.8–T3.15: home cross-series (`index` con últimos 10 episodios), `sitemap_index`/`sitemap_series`, feeds RSS/Atom/podcast, y el resto de integraciones JSON-LD.

## Phase 3.2 — Home, Sitemap & Feeds (T3.8–T3.15) — CERRADA (2026-12-17)

Spec: `openspec/changes/series-episodes-refactor/specs/public_handlers.md`.
Precedente: Fase 3.1 (T3.1–T3.7) cerrada en `29036e0`.

### Decisiones (usuario, 2026-12-17)

- **Reescritura in-place**: `/`, `/sitemap.xml`, `/feed.xml` y `/atom.xml` pasan a leer del modelo nuevo (series/episodes/pages). Los handlers de detalle legacy se mantienen.
- **Feed de podcast por serie** en `/<serie>.xml`; se retira la ruta legacy `/podcast/feed.xml`.
- **Sitemaps por serie + páginas**: `/sitemap.xml` (índice) + `/sitemap/<serie>.xml` (episodios con `<lastmod>`) + `/sitemap/pages.xml`.
- **JSON-LD**: sin `SoftwareApplication`; solo BlogPosting / PodcastEpisode / VideoObject.

### Restricción técnica (motor de rutas)

`matchit 0.8.4` (motor de Axum 0.8) **no soporta sufijos dinámicos** (`/{slug}.xml`); confirmado en el README de la crate. El feed `/<serie>.xml` se resuelve en `public_fallback` mediante un helper de `src/public/sitemap.rs`, no como ruta.

### Tareas (TDD)

- [x] **T3.8** Home cross-series: nuevo `EpisodeRepo::list_recent_published(pool, limit) -> Paginated<EpisodeWithSeries>` (reutiliza `EpisodeWithSeries` de Fase 2; orden `published_at DESC`, solo publicados). `home` (handlers.rs:211) lista hasta 10 episodios; tarjeta con series title, episode title, fecha, excerpt y link vía `episode_public_url`. Actualizar `templates/home.html`. Se elimina la paginación `?page` de la home (la spec solo pide "up to 10").
- [x] **T3.9** Sitemaps: `sitemap_index` (`/sitemap.xml`) con un `<sitemap>` por serie publicada + uno de páginas; `sitemap_child` (`/sitemap/{file}`) despacha `pages.xml` (urlset de páginas) y `<slug>.xml` (`sitemap_series`); `sitemap_series` emite urlset de episodios publicados con `<lastmod>`. Se retiran los chunks numéricos legacy.
- [x] **T3.10** Feeds: `rss_feed` (`/feed.xml`, RSS 2.0) y `atom_feed` (`/atom.xml`, Atom) con los últimos episodios publicados cross-series; `podcast_feed` iTunes por serie servido en `/<serie>.xml`.
- [x] **T3.11** Templates: actualizar `templates/home.html` (los sitemaps/feeds se generan en Rust, como hoy).
- [x] **T3.12** Tests: reescribir `tests/sitemap_feeds_test.rs` y los tests de home de `tests/public_ssr_seo_test.rs` al modelo nuevo; cubrir índice (serie+páginas), hijo por serie, `pages.xml`, RSS/Atom, feed iTunes (`/<serie>.xml` con enclosure e `itunes:*`), 404 de `/<slug>.xml` inexistente, `content-type` XML, y que `/podcast/feed.xml` ya no responde.
- [x] **T3.13 / T3.14 / T3.15** JSON-LD: ya implementados en Fase 3.1 (`src/json_ld.rs`, 4 tests, integrados en `episode_detail`/`series.html`/`episode.html`). Verificar y marcar `[x]`.

### Desviación deliberada: caché del sitemap

Se retira la caché RAM del sitemap legacy (`src/public/sitemap.rs`, `AppState::sitemap_cache`) en este slice: los sitemaps se generan bajo demanda (sitio con 0 datos; la invalidación correcta abarcaría tres tablas y los paths de escritura son de fases posteriores). Reevaluar cuando existan esos paths.

### Invariantes a preservar

- `/sitemap.xml` responde 200 XML y figura en `robots.txt` (`tests/url_invariants_test.rs`).
- Nunca un 404 sin consultar `redirects` (helper `try_redirect`).
- `episode_public_url` (`src/public/urls.rs`) como fuente única de URLs.
- Rutas de detalle legacy intactas.

### Verificación de cierre

`cargo fmt --check` · `cargo clippy --all-targets -- -D warnings` · `cargo test` (suite completa) · auditoría `@rust-reviewer` antes del commit.

## Acta de cierre — Fase 3.2 (2026-12-17)

Estado: **verde y auditada**, lista para commit.

**Implementación**
- `EpisodeRepo::list_recent_published(pool, limit)` (nuevo): JOIN episodes+series, `e.status='published' AND e.published_at IS NOT NULL AND s.status='published'`, `ORDER BY published_at DESC`.
- `home`: hasta `per_page.min(10)` episodios cross-series; sin paginación `?page`.
- `src/public/sitemap.rs` reescrito: `/sitemap.xml` (índice por serie + páginas), `/sitemap/<serie>.xml` (urlset con `<lastmod>`), `/sitemap/pages.xml`, `/feed.xml` (RSS 2.0), `/atom.xml` (Atom), `series_podcast_feed` (iTunes por serie). `robots.txt` intacto. Caché RAM retirada (`invalidate()` no-op).
- `public_fallback`: reconoce `^/[^/]+\.xml$` y sirve el feed de podcast por serie.
- `src/web.rs`: retirada la ruta `/podcast/feed.xml`; eliminado `AppState::sitemap_cache`.
- `templates/home.html`: itera episodios.

**Verificación (medida sobre el árbol final)**
- `cargo fmt --check` limpio.
- `cargo clippy --all-targets -- -D warnings` limpio.
- `cargo test --no-fail-fast`: 38 targets, **726 passed / 0 failed / 6 ignored**.
- `#[ignore]` con motivo (premisa legacy sustituida por la reescritura in-place): `legacy_posts` 2, `security_hardening_test` 2, `web.rs` 1 (`cfg(mcp)`). Cobertura equivalente nueva en `tests/sitemap_feeds_test.rs` (incl. `sitemap_series_reflects_episode_delete`).
- Auditoría `@rust-reviewer`: **APTO PARA COMMIT**, 0 bloqueantes.

**Deuda registrada**
- `legacy_admin_17_mcp_http_endpoint` falla bajo `--features mcp` (espera 401, recibe 404) — **preexistente**, probado en un worktree en HEAD `b5ccacd`; `mcp` está OFF por defecto y no hay CI que lo compile. Fuera del alcance de este slice.
- `public::sitemap::invalidate()` es no-op; `src/api/posts.rs` aún lo invoca (limpiar cuando se retire el modelo legacy).
- `PublicListQuery`/`list_published_public` en `src/public/db.rs` quedan `#[allow(dead_code)]` (huérfanos tras mover home).

## Phase 4 — Redirects Middleware (T4.1–T4.5) — CERRADA (2026-12-17)

Spec: `openspec/changes/series-episodes-refactor/specs/redirects_middleware.md`.
Precedente: Fase 3.2 cerrada en `66b35ab`.

### Placeholders soportados (definición)

Conjunto definido y soportado: `{number}`, `{slug}`, `{season}`, `{series_slug}` (contratos de la spec L50, `specs/admin_ui.md` L115, T4.2 y este PLAN). El token `{year}` que aparecía en un ejemplo ilustrativo del escenario "Pattern with season" era una errata; se eliminó de la spec (0 apariciones en `openspec/` y `PLAN.md`).

### Tareas (TDD)

- [x] **T4.1** `redirect_middleware` en `src/public/redirects.rs`: prioridad serie-específica → global → normalización de barra final.
- [x] **T4.2** Resolución de patrones vía `redirect_repo::resolve_redirect_with_db` (sin duplicar lógica de patrones).
- [x] **T4.3** `tests/redirect_middleware.rs` (12 tests, escenarios BDD de la spec).
- [x] **T4.4** Registro en `src/web.rs` como layer del router público, antes del fallback/404.
- [x] **T4.5** RED → GREEN.

### Invariantes a preservar

- Nunca un 404 sin consultar `redirects`: `redirect_middleware` + `public_fallback` (última defensa), ambos DB-aware.
- Exenciones: `/api*`, `/admin*`, `/mcp` (path configurable en vivo), `/health`, `/health/`, ficheros con extensión.
- Seguridad: `is_safe_redirect_target` + `is_self_loop`; query string preservado en el 301 de barra final; sin bucles.

### Acta de cierre — Fase 4 (2026-12-17)

Estado: **verde y auditada**, lista para commit.

**Implementación**
- `redirect_middleware` (`src/public/redirects.rs`): exención vía `is_exempt_with_mcp` → `redirect_repo::list` + `resolve_redirect_with_db` → redirect seguro (status del registro) o continuación; reintento sobre el path normalizado antes del 301 de barra final; fallback a `next`.
- `public_fallback`: pasa de `lookup_redirect` simple a resolución DB-aware antes del 404.
- `src/web.rs`: registra `redirect_middleware` como layer del router público (coexiste con `trailing_slash_middleware`).
- `tests/redirect_middleware.rs` (nuevo, 12 tests).

**Verificación (medida sobre el árbol final)**
- `cargo fmt --check` limpio.
- `cargo clippy --all-targets -- -D warnings` limpio.
- `cargo test --no-fail-fast`: 39 targets, **738 passed / 0 failed / 6 ignored**.
- Auditoría `@rust-reviewer`: **APROBADO**, 0 bloqueantes.

**Deuda registrada**
- Token `{year}` no implementado (no forma parte del conjunto definido); si se desea URL por fecha (`/blog/{year}/{slug}/`), es un cambio de feature aparte.

## Phase 6 — Contact Page (T6.1–T6.6) — CERRADA (2026-12-18)

Spec: `openspec/changes/series-episodes-refactor/specs/contact_page.md` (enmendada: sin HTMX, form nativo + 303, nota SSRF).
Precedente: Fase 5 cerrada en `0930995`. Issue #85 · Plan `plans/PLAN-029-ARCHIVED.md` · Docs `docs/contact-page.md`.

### Tareas (TDD)

- [x] **T6.1** Handlers `contact_get`/`contact_post` (`src/public/contact.rs`).
- [x] **T6.2** `templates/contact.html` (form POST nativo + honeypot oculto; sin HTMX).
- [x] **T6.3** Rate-limiter: DashMap + purga TTL throttled (60 s), 5/hora por SHA256(IP).
- [x] **T6.4** Webhook (reqwest) + SMTP (lettre) tras trait `ContactSender` (mockeable vía `contact_sender_override`).
- [x] **T6.5** `tests/contact_handler.rs`: 11 tests (8 escenarios BDD + validador SSRF + purga); regresión de shadowing en `tests/public_series_episode.rs`.
- [x] **T6.6** RED → GREEN → REFACTOR.

### Audit (rust-reviewer) y correcciones

- SSRF `contact_webhook_url`: validador en alta de settings + runtime; solo HTTPS; rechaza `localhost` e IPs loopback/privadas/link-local/no especificadas (v4+v6, ULA `fc00::/7`). Nota en spec.
- Deadlock DashMap en `try_acquire` (purge global con el lock del shard tomado): purge movido fuera del lock — colgaba el primer POST de cada IP.
- IPv6 entre corchetes en `host_str()` (`[::1]`): normalización antes de parsear (ambos validadores).
- `client_ip_hash` fuera del contexto del template; rate-limiter de init eager; `smtp_user` sin validator de email; `autocomplete="nope"` en honeypot; `smtp_pass` secreto (has_value/masked); funciones muertas anidadas en `src/web.rs` eliminadas.

### Verificación (medida sobre el árbol final)

- `cargo fmt --check` limpio.
- `cargo clippy --all-targets -- -D warnings` limpio.
- `cargo test --no-fail-fast`: 42 targets, **766 passed / 0 failed / 6 ignored** (baseline 754 + 12 nuevos).
- Audit inicial BLOQUEADO (1 crítico SSRF + 2 mayores); correcciones aplicadas y verificadas con gate completo por el director (suite + clippy + 11/11 tests de contacto).

### Deuda registrada

- Sombra de slug: una page con slug `contacto` queda tapada por el handler (deuda: rechazar ese slug en la admin API).
- Rate-limit bajo `TRUST_PROXY` con fallback «0.0.0.0» si el proxy no es confiable (deuda Fase 5).
- Sin persistencia de mensajes de contacto (una bandeja sería fase nueva).
