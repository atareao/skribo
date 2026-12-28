# Admin: retirar vista legacy Posts y arreglar vista Series

**Issue:** #117 · **PR:** #123 (merge `ee7cc6a`) · **Change openspec:** `2026-12-27-admin-series-posts-fix` (archivado) · **Plan:** `plans/PLAN-042-ARCHIVED.md`

## Qué es

Cierre de la deuda operativa de la vista Series del panel admin y retirada de la
vista legacy Posts, que no tiene sentido en Model B (sustituida por
Episodios/Series). Seis frentes:

1. **Retiro vista legacy Posts**: componente `Posts.tsx`, ruta `/admin/posts` y
   entrada de menú eliminados. Los editores `posts/new` y `posts/:id` se
   conservan.
2. **Paginación real de Series en backend**: `LIMIT`/`OFFSET` en SQL y `total`
   real (COUNT) con los mismos filtros.
3. **Tipos válidos**: solo `post`, `podcast`, `show` en todos los selectores
   (antes aparecían `lesson` y `newsletter`, que no existen en el esquema).
4. **Selector de estado arreglado**: `SeriesStatus` frontend alineado con el
   backend (`draft`/`published`/`archived`; antes era `active`/`archived`,
   que el backend mapeaba silenciosamente a draft).
5. **Acciones en la lista**: sin link de fila; Editar navega a la edición
   completa; Mostrar abre la URL pública; Borrar con Popconfirm.
6. **Acciones en el detalle**: Mostrar y Borrar añadidos (la edición ya
   existía).

## Ficheros implicados

### Backend

- `src/content/series_repo.rs` — `list(pool, type, status, limit, offset)`
  devuelve `(Vec<Series>, i64)`: COUNT real + página con `LIMIT`/`OFFSET`.
  `list_by_type` adapta su firma.
- `src/api/series.rs` — `list_series` aplica paginación (default limit 20) y
  devuelve `total` real; `reorder_series` desempaca la nueva tupla.
- `src/public/sitemap.rs` — adaptado a la nueva firma de `series_repo::list`.
- `tests/series_repo.rs`, `tests/admin_api.rs` — tests de paginación (página
  1/2, filtro por tipo, filtro por estado). Los tests de listado limpian los
  datos seed de la migración antes de contar.

### Frontend

- `admin-ui/src/types/content.ts` — `SeriesType = 'post'|'podcast'|'show'`;
  `SeriesStatus = 'draft'|'published'|'archived'`.
- `admin-ui/src/utils/series-labels.ts` (nuevo) — labels/colores/opciones de
  filtro únicos para tipo y estado de serie.
- `admin-ui/src/pages/SeriesList.tsx` — filtros con opciones válidas; fila sin
  link; Editar → `navigate('/admin/series/:id')`; botón Mostrar
  (`/<slug>/`, `target=_blank`, solo `published`); Borrar con Popconfirm; el
  modal/drawer pasa a ser solo de creación.
- `admin-ui/src/pages/SeriesDetail.tsx` — acciones Mostrar y Borrar en el
  PageHeader (Borrar: Popconfirm + `useDeleteSeries` + navigate a la lista);
  etiqueta de estado del header con labels del helper.
- `admin-ui/src/pages/EpisodesList.tsx`, `EpisodeEditor.tsx` — labels de tipo
  importados del helper compartido (antes duplicados con lesson/newsletter).
- Retirada: `Posts.tsx`, `Posts.test.tsx`, ruta en `router.tsx`, item de menú
  en `AdminLayout.tsx` (selección de sección cae a `/admin/series` para rutas
  `/admin/posts*`).

## Cómo funciona

- **Paginación**: el frontend envía `limit`/`offset` en la query; el backend
  cuenta con COUNT bajo los mismos filtros y pagina en SQL. La respuesta
  `{items, total, limit, offset}` alimenta el `Pagination` de AntD.
  `series_repo::list` con `limit=None` devuelve todo (sitemap/reorder).
- **URL pública de serie**: `/<slug>/` (la landing solo se renderiza si
  `status=published`). En dev Vite se absolutiza a `http://127.0.0.1:8080`
  (mismo patrón que usaba la vista Posts legacy).
- **Filtros tolerantes**: `SeriesType::from_str`/`SeriesStatus::from_str` en el
  backend siguen con fallback silencioso (post/draft) para valores
  desconocidos; el frontend ya no envía valores inválidos.

## Decisiones

- **Delete sigue siendo hard DELETE** (`DELETE FROM series`), aunque
  `admin_api` spec decía "suave": se decide mantener la implementación actual
  y abrir issue aparte si se quiere soft delete.
- **Helper compartido** `series-labels.ts` en vez de triplicar `TYPE_LABELS`
  (SeriesList/EpisodesList/EpisodeEditor).
- **Editores `posts/new` y `posts/:id` conservados**: solo se retira el
  listado legacy; los editores siguen referenciados por flujos existentes.
- **Botón Mostrar solo para publicadas**: la landing pública 404 si la serie
  no está publicada.

## Follow-ups

- Issue aparte: soft delete de series (status=archived) vs hard DELETE.
- Issue aparte: `is_reserved_slug` en `src/public/handlers.rs` no incluye
  `inbox` aunque la spec lo lista como reservado.
- #120: episodios de serie paginados en backend con filtros y orden (siguiente
  feature; toca la misma zona admin).
- Cierre de issues #114/#115/#116 (PRs mergeados sin "Closes #n").