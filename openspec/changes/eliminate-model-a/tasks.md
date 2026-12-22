# TDD Task Checklist: Eliminar Modelo A → consolidar en Modelo B

> Issue: #106 · Plan: plans/PLAN-036.md · Estrategia: por fases, PRs a development.
> Decisión: sin migración de datos; re-import limpio del WXR real.

## Phase 1 — Importador → Modelo B
- [ ] T1.1 Tests RED en `tests/import_*` que esperen filas en `series`/`episodes`/`pages` (no en `posts`).
- [ ] T1.2 Reescribir `src/import/wxr.rs`: mapear a `SeriesType`/episodios en vez de `PostType`.
- [ ] T1.3 Reescribir `src/import/persist.rs`: INSERT en `series`/`episodes`/`pages`, `episode_terms`; metadatos `EpisodeMeta` (audio/video/software).
- [ ] T1.4 Ajustar `src/import/run.rs` (dry-run, reporte, conteos) y `src/import/media.rs` (external_id de episodios).
- [ ] T1.5 GREEN: `cargo test import` + `cargo clippy -- -D warnings`.

## Phase 2 — Backend: retirar Modelo A
- [ ] T2.1 Eliminar `PostType`/`Post`/`NewPost` y CRUD/FTS de posts (`src/content/{models,db,repos}.rs`) y sus tests inline.
- [ ] T2.2 Eliminar `src/api/posts.rs` y sus rutas en `src/api.rs` (`/api/admin/posts*`, `/api/admin/search`); reapuntar búsqueda admin a `episodes_fts`.
- [ ] T2.3 Eliminar handlers públicos legacy en `src/public/handlers.rs` y sus rutas (solo conservar las de Modelo B); adaptar `resolve_*`.
- [ ] T2.4 Eliminar `src/public/db.rs` legacy y la rama legacy de `src/public/seo.rs`; JSON-LD solo vía `src/json_ld.rs`.
- [ ] T2.5 Adaptar `src/mcp.rs` a tools de series/episodios/páginas (retirar `list_posts`/`get_post`/`create_post`/`update_post`/`delete_post`).
- [ ] T2.6 Adaptar `src/public/sitemap.rs`, feeds y `src/api/templates.rs::preview_context` a Modelo B.
- [ ] T2.7 Eliminar plantillas legacy (`detail/chapter/tutorial/podcast/software/taxonomy.html`).
- [ ] T2.8 Eliminar/adaptar tests legacy (`legacy_*.rs`, `content_posts_test.rs`, `admin_post_meta_test.rs`, `posts_external_id_test.rs`, `full_text_search_test.rs`, `reindex_test.rs`).
- [ ] T2.9 GREEN: `cargo test` + clippy + fmt; `url_invariants_test` y `redirect_middleware` verdes.

## Phase 3 — admin-ui: retirar Modelo A
- [ ] T3.1 Eliminar `pages/{Posts,PostNew,PostEdit,PostEditor}.tsx`, `hooks/usePostEditorState.ts`, `components/post-editor/*`.
- [ ] T3.2 Quitar rutas `posts*` de `router.tsx` y la entrada *Posts* de `AdminLayout.tsx`; añadir entrada *Episodes* si falta.
- [ ] T3.3 Eliminar `api/client.ts::deletePost` y la parte legacy de `types/content.ts`.
- [ ] T3.4 GREEN: `npx tsc -b` + `eslint` + vitest focalizados.

## Phase 4 — Migración de esquema + re-import limpio
- [ ] T4.1 Migración `up.sql`: DROP `posts`, `posts_fts`(+triggers), `podcast_episodes`, `software_profiles`, `comments_legacy`, `_legacy_*`; crear `episode_terms` y migrar nomenclatura.
- [ ] T4.2 Migración `down.sql` funcional (recrea tablas legacy mínimas para no romper el runner).
- [ ] T4.3 Test `tests/migration.rs`: tras migrar no existen tablas legacy y sí Modelo B.
- [ ] T4.4 Re-importar limpio el WXR real de atareao.es sobre BD nueva; verificar podcast como serie+episodios, páginas y comentarios.
- [ ] T4.5 Redesplegar `skribo-local` y comprobar home/serie/episodio/feed.

## Phase 5 — Spec/doc
- [ ] T5.1 Limpiar requisitos legacy de `openspec/specs/*` (delta de este change) y `openspec validate --change eliminate-model-a`.
- [ ] T5.2 Actualizar `AGENTS.md` (modelo de datos → Modelo B) y `docs/series-episodes-model.md`.
- [ ] T5.3 Archivar este change y `plans/PLAN-036.md` al completar.

## Anexo Fase 1 — Guía de mapeo WXR → Modelo B

| `wp:post_type` | Serie | Type | Episodios |
|---|---|---|---|
| `post` | `blog` | `post` | cada post |
| `page` | — | — | tabla `pages` |
| `podcast` | `podcast` | `podcast` | cada ítem (con `meta.audio`) |
| `tutorial` | **una por tutorial** (slug=tutorial) | `show` | sus `chapter` hijos |
| `software` | `software` | `show` | cada ítem (vídeo desde contenido) |
| `aplicaciones` | `aplicaciones` | `show` | cada ítem (vídeo desde contenido) |
| CPT desconocido | slug=`wp:post_type` | `post` | cada ítem |

### Metadatos del CPT podcast (claves reales del WXR de atareao.es)
| Meta WP | Destino `episodes.meta` | Notas |
|---|---|---|
| `number` | `episodes.number` | entero |
| `season` | `episodes.season` | entero |
| `mp3-url` | `audio.url` | decodificar doble URL-encoding de Anchor |
| `duration` (`HH:MM:SS`) | `audio.duration` | convertir a segundos |
| `anchor-guid` | `audio.guid` | |
| `_atareao_podcast_audio_length` | `audio.size_bytes` | PHP serializado → campo `bytes` |
| (constante) | `audio.mime` | `audio/mpeg` |
| `youtube_url` | `video.{url,platform,embed_id}` | platform `youtube` |
| `transcript-srt` | `custom.transcript_srt` | **ID de adjunto** → resolver URL |
| `_thumbnail_id` | imagen del episodio | vía `media_files` |

Trampas: `duration` es `HH:MM:SS`; `_atareao_podcast_audio_length` es PHP serializado; `transcript-srt` es un ID de adjunto; `mp3-url` puede venir doblemente URL-encoded; no hay `<enclosure>`.

### Extracción de vídeo de YouTube desde el contenido
Para `software`, `aplicaciones`, capítulos de tutorial y tutoriales sin meta de vídeo: extraer la URL de YouTube de `content:encoded` (formatos `youtube.com/watch?v=`, `youtu.be/`, `youtube.com/embed/`) → `meta.video = {url, platform:"youtube", embed_id}`. El meta explícito `youtube_url`, si existe, tiene prioridad.
