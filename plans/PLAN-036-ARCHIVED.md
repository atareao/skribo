# PLAN-036 — Eliminar Modelo A y consolidar en Modelo B (series + episodes + pages + comments)

- **Issue:** #106 (paraguas #92, ítem "tablas legacy")
- **Estado:** DRAFT — aprobado enfoque (re-import limpio, sin migración de datos); pendiente gate SDD de la propuesta OpenSpec
- **Fecha:** 2026-12-22

## Objetivo
Eliminar por completo el Modelo A (tabla `posts` con 7 `post_type` + `podcast_episodes` + `software_profiles` + `posts_fts`) y consolidar el sistema en el Modelo B (`series` + `episodes` + `pages` + `comments` + `episodes_fts`), reescribiendo el importador de WordPress para producir Modelo B y migrando el contenido ya importado. Preservar URLs y SEO (requisito duro).

## Diagnóstico
- La migración `migrations/20261216000000_series_episodes_refactor.up.sql` es **aditiva**: crea las tablas del Modelo B y copia datos desde `posts`, pero **no elimina** `posts`/`podcast_episodes`/`software_profiles` (su `proposal.md` las listaba como "archivos eliminados", cosa que no se hizo).
- El Modelo B está **implementado end-to-end**: repos `src/content/{series,episode,page,comment,redirect}_repo.rs`, API `src/api/{series,episodes,pages,comments}.rs`, handlers públicos `series_detail`, `episode_detail_public`, `series_or_page_detail`, y admin-ui `Series/Episodes/Pages/Comments`.
- El importador (`src/import/*`) escribe **solo** en `posts`. Por eso la BD local tiene `posts=1862`, `episodes=0`, `pages=0`, `comments=0`.
- El panel admin-ui monta rutas de AMBOS modelos (`posts*` y `series/episodes/pages/comments`).
- `openspec/specs/database/spec.md` es contradictorio: mantiene los requisitos legacy (crear `posts` con 7 tipos, `podcast_episodes`) y añade los de Series/Episodios.

## Alcance (5 fases)
1. **Importador → Modelo B** (`src/import/*`): dejar de escribir `posts` y mapear cada CPT a serie+episodios: `post`→serie `blog` (cada post un episodio); `page`→tabla `pages`; CPT `podcast`→serie `podcast` (episodios con `meta.audio`); CPT `tutorial`→**una serie por tutorial** (cada `chapter` hijo un episodio); CPT `software`→serie `software` (**show**); CPT `aplicaciones`→serie `aplicaciones` (**show**); CPT desconocido→serie con slug = `wp:post_type`. Metadatos a `EpisodeMeta`. Para `software`/`aplicaciones`/tutoriales/capítulos, extraer la URL de YouTube del contenido (`content:encoded`) → `meta.video`.
2. **Backend Modelo A → fuera:** eliminar `src/content/models.rs` (enum `PostType`) y `src/content/repos.rs` (repos de posts), `src/api/posts.rs`, handlers públicos legacy (`post_detail`, `page_detail`, `note_detail`, `podcast_detail`, `software_detail`, `tutorial_index`, `chapter_detail`, `category_detail`, `tag_detail`), y todo lo que dependa de `posts`: MCP (`src/mcp.rs`), sitemap (`src/public/sitemap.rs`), feeds, búsqueda (unificar en `episodes_fts`), JSON-LD (`src/json_ld.rs`), SEO y redirects. Retirar de `src/web.rs`/`src/public/handlers.rs` las rutas legacy, conservando las del Modelo B y los invariantes de URL/redirect.
3. **admin-ui Modelo A → fuera:** eliminar páginas `Posts/PostNew/PostEdit/PostEditor`, sus entradas en `admin-ui/src/router.tsx`, `admin-ui/src/api`, hooks y menú/Dashboard. Dejar solo `Series/Episodes/Pages/Comments`.
4. **Migración de esquema (sin migración de datos):** nueva migración sqlx (UP/DOWN) que ELIMINE las tablas legacy (`posts`, `posts_fts`, `podcast_episodes`, `software_profiles`, `comments_legacy`, `_legacy_*`, `redirects_new` si queda). Decisión del usuario: NO se re-mapea el contenido existente; se re-importa el WXR real de atareao.es desde cero apuntando a Modelo B.
5. **Spec/doc:** limpiar requisitos legacy de `openspec/specs/database/spec.md`; actualizar `AGENTS.md` (sección modelo de datos); crear `docs/series-episodes-model.md` si falta.

## Tareas
- [ ] Fase 1: reescribir `src/import/{wxr,persist,run,media}.rs` para Modelo B.
- [ ] Fase 1: tests de importación RED→GREEN (`tests/import_*`).
- [ ] Fase 2: eliminar Modelo A backend + adaptar MCP/sitemap/feeds/search/JSON-LD/SEO.
- [ ] Fase 2: actualizar/eliminar tests legacy (`tests/legacy_*.rs`, `content_posts_test.rs`).
- [ ] Fase 3: eliminar Modelo A admin-ui + navegación.
- [ ] Fase 4: migración UP/DOWN que DROPea las tablas legacy (sin re-mapeo de datos).
- [ ] Fase 4: re-importar limpio el WXR real de atareao.es (podcast como serie+episodios, páginas y comentarios) y verificar.
- [ ] Fase 5: limpiar `openspec/specs/database/spec.md` y `AGENTS.md`.

## Riesgos
- **URLs/SEO:** el sitio público debe conservar rutas y redirecciones. Cubrir con `tests/url_invariants_test.rs`, `redirect_middleware.rs`.
- **Pérdida de datos:** el drop es destructivo; el usuario acepta re-importar todo, pero se recomienda backup de la BD antes de la migración y DOWN funcional.
- **Contenido precompilado:** `content_html` se guarda al persistir; si cambia el pipeline, `skribo reindex`.
- **MCP/colaboradores externos:** el contrato MCP puede exponer posts legacy → versionar/deprecar con aviso.
- **Spec contradictorio:** resolver el delta OpenSpec antes de codificar.

## Verificación (Definition of Done)
- Cero referencias a `PostType`, `post_type`, tabla `posts`, `podcast_episodes`, `software_profiles` en `src/` y `admin-ui/src/`.
- `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check` verdes.
- `npx tsc -b` y vitest verdes en `admin-ui`.
- Import WXR de atareao.es produce Series+Episodios (podcast incluido), `pages` y `comments` correctos.
- Sitio público y panel sirven exclusivamente Modelo B, con URLs/SEO preservados.

## Estrategia
Por fases, manteniendo el sitio funcionando hasta la Fase 4 (drop de tablas legacy + re-import limpio). Cada fase con su ciclo SDD+TDD y PR a development.