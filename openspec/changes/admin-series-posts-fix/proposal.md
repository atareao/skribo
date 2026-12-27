# Proposal: Admin — retirar vista legacy Posts y arreglar vista Series

**Issue:** #117 — https://github.com/atareao/skribo/issues/117
**Plan:** `plans/PLAN-042.md`

## Goal

Cerrar la deuda operativa de la vista Series del panel admin y retirar la vista
legacy Posts, que ya no tiene sentido en Model B (sustituida por Episodios/Series).

## Scope

### 1. Retirar vista legacy `Posts`

- Eliminar `admin-ui/src/pages/Posts.tsx`, `Posts.test.tsx` y su ruta lazy en
  `admin-ui/src/router.tsx` (`posts` → Posts.tsx; se conservan `posts/new` y
  `posts/:id` si siguen en uso, o se retiran también si no — verificar uso).
- Eliminar la entrada `Posts` del menú lateral en
  `admin-ui/src/components/AdminLayout.tsx` (`NAV_ITEMS`).
- Actualizar `App.router.test.tsx` (test de navegación a Posts) para que ya no
  espere la vista retirada.
- Marcar el spec `openspec/specs/admin-posts/spec.md` (Requirement: Post Listing
  and Filtering) como eliminado vía delta `## REMOVED Requirement`.

### 2. Paginación real de Series en backend

- `src/content/series_repo.rs::list` — aplicar `LIMIT`/`OFFSET` en SQL y añadir
  `count_series` con los mismos filtros (patrón ya usado en redirects:
  `admin_api` spec :116-127 "Listado pagina en SQL con total real").
- `src/api/series.rs::list_series` — devolver `total` real (COUNT) en vez de
  `items.len()`.
- Filtros `type`/`status`: mantener tolerancia actual (fallback silencioso) pero
  documentar; el frontend dejará de enviar valores inválidos.

### 3. Tipos válidos en selectores

- `admin-ui/src/pages/SeriesList.tsx` — `TYPE_FILTER_OPTIONS` y `TYPE_LABELS`:
  quitar `lesson` y `newsletter`; solo `post`, `podcast`, `show`.
- `admin-ui/src/pages/EpisodesList.tsx` y `EpisodeEditor.tsx` — `TYPE_LABELS`
  locales: quitar `lesson`/`newsletter`.
- `admin-ui/src/types/content.ts` — `SeriesType`: reducir a
  `'post' | 'podcast' | 'show'` (el backend solo tiene 3; CHECK en migración).
- Extraer labels a un helper compartido (`episode-helpers.ts` o nuevo
  `series-helpers.ts`) para evitar la triplicación.

### 4. Selector de estado de Series

- `admin-ui/src/types/content.ts` — `SeriesStatus`: alinear con backend
  `'draft' | 'published' | 'archived'` (hoy es `'active' | 'archived'`,
  desincronizado; causa raíz del bug).
- `SeriesList.tsx` — `STATUS_FILTER_OPTIONS` y `STATUS_META`: usar los tres
  estados del backend.

### 5. Acciones en la lista de Series

- Quitar el link de la fila (título ya no navega).
- Botón **Editar** → navegar a `/admin/series/:id` (edición completa) en vez de
  abrir modal inline.
- Añadir botón **Mostrar** → abrir `/<slug>/` en pestaña nueva (patrón
  `Posts.tsx::publicPostUrl`; solo si `status === 'published'`).
- Mantener botón **Borrar** con `Popconfirm` (usa `deleteSeries`, ya existe).

### 6. Acciones en el detalle de serie (`/admin/series/:id`)

- `SeriesDetail.tsx` — añadir en `PageHeader` (o barra de acciones):
  - **Mostrar**: enlace a `/<slug>/` en pestaña nueva.
  - **Borrar**: `Popconfirm` + `useDeleteSeries` (hook ya existe) + navigate a
    `/admin/series` tras borrar.
- La edición ya funciona (`handleSaveGeneral`/`handleSaveIntro` vía PUT); el
  issue pide que el botón Editar de la lista lleve aquí.

## No incluye

- Cambios en el pipeline de Markdown, FTS, migraciones de esquema.
- Cambios en la URL pública de series (`/{slug}/` ya resuelve por slug).
- La ambigüedad delete suave vs hard de `admin_api` spec (seguirán hard DELETE
  como hoy; abrir issue aparte si se quiere soft delete).

## Impact

### Contratos

**Backend (Rust):**
- `series_repo::list(pool, type, status, limit, offset) -> (Vec<Series>, i64)` —
  firma cambia: añade `limit`/`offset` y devuelve total.
- `series_repo::count_series(pool, type, status) -> i64` — nueva función.
- `api::series::list_series` — misma respuesta `{items,total,limit,offset}` pero
  `total` real.

**Frontend (TypeScript):**
- `types/content.ts`: `SeriesType = 'post'|'podcast'|'show'` (era 5 valores);
  `SeriesStatus = 'draft'|'published'|'archived'` (era 2).
- Nuevos helper compartidos de labels de tipo/estado.
- `SeriesList.tsx`: acciones de fila cambian (sin link, Editar navega, Mostrar
  nuevo).
- `SeriesDetail.tsx`: nuevas acciones Borrar/Mostrar.
- `router.tsx` + `AdminLayout.tsx`: retirada ruta e item de menú Posts.

### Escenarios BDD

**Retirada Posts legacy:**
- Given el panel admin
- When el usuario abre el menú lateral
- Then no existe la entrada "Posts" ni la ruta `/admin/posts` renderiza la vista
  legacy (redirige a `/admin`).

**Paginación backend:**
- Given 25 series en la BD
- When `GET /api/admin/series?limit=10&offset=0`
- Then `items.length === 10` y `total === 25`.
- Given filtro `type=podcast`
- When `GET /api/admin/series?type=podcast&limit=5&offset=0`
- Then solo devuelve podcasts y `total` cuenta solo podcasts.

**Tipos válidos:**
- Given la vista Series
- When el usuario abre el selector de tipo
- Then solo ve Post, Podcast y Show (sin Lección ni Newsletter).

**Estado:**
- Given la vista Series
- When el usuario filtra por `published`
- Then el backend devuelve solo series con `status='published'`.

**Acciones lista:**
- Given la vista Series con una serie `published` slug `mi-serie`
- Then la fila no tiene link; botón Editar navega a `/admin/series/:id`;
  botón Mostrar abre `https://<site>/mi-serie/`.

**Acciones detalle:**
- Given `/admin/series/:id` de una serie existente
- Then existen acciones Mostrar (enlace público) y Borrar (Popconfirm + DELETE +
  vuelta a la lista).

## Riesgos

- `admin-posts` spec queda huérfano al retirar la vista → delta REMOVED.
- `App.router.test.tsx` y `AdminLayout.test.tsx` referencian Posts → actualizar.
- `SeriesType` se reduce: revisar todos los usos de `'lesson'`/`'newsletter'`
  en el frontend (rg) para no romper tsc.