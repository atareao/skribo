# Proposal: series-list-view

Issue: por asignar · Plan: `plans/PLAN-045.md` (por crear)

## Goal

Mejorar la vista de series del admin (`/admin/series`, componente `SeriesList`)
con cuatro cambios pedidos:

1. **Quitar** la descripción del encabezado («Gestiona las series de contenido
   (artículos, podcast, vídeo).»).
2. **Filtro por título**: caja de texto que filtra las series por título,
   alineada con los combos de tipo/estado. La spec `admin_ui` ya preveía
   «búsqueda» entre los filtros, pero el backend nunca la implementó.
3. **Alinear el botón «Nueva serie»** con los combos: deja de vivir en el
   `extra` del `PageHeader` y pasa a la fila de filtros.
4. **Datos de episodios en la tabla**: cada fila muestra el **número de
   episodios** y la **fecha del último episodio**. Hoy la columna «Episodios»
   existe pero siempre muestra «—» porque el backend no devuelve el dato.

## Decisiones de diseño (a confirmar)

- **`episodes_count`** = recuento **total** de episodios de la serie (todos los
  estados: `draft`/`published`/`scheduled`/`archived`).
  *Alternativa:* contar solo los publicados.
- **`last_episode_at`** = fecha del episodio más reciente =
  `MAX(COALESCE(published_at, created_at))` sobre los episodios de la serie.
  Sigue la convención del repo (la fecha visible de un episodio es
  `published_at ?? created_at`, cf. `SeasonEpisodeTable.tsx`). `null` si la
  serie no tiene episodios.
  *Alternativa:* `MAX(published_at)` contando solo publicados (último
  *publicado*; `null` si no hay ninguno).
- **Filtro por título** = query param `q`; `WHERE title LIKE '%'||q||'%'`
  (SQLite: case-insensitive para ASCII). Se combina (AND) con `type`/`status`;
  `q` ausente o en blanco se ignora.

## Scope

### Backend

- `src/content/series_repo.rs`:
  - `list()` recibe `q: Option<&str>` y añade `title LIKE ?` a las cláusulas
    WHERE (además de `type`/`status`).
  - El listado enriquece cada serie con `episodes_count` y `last_episode_at`
    mediante subconsultas correlacionadas sobre `episodes` (aprovecha el
    índice `idx_episodes_series_status_pub`).
- `src/api/series.rs`:
  - `ListParams` añade `q: Option<String>`.
  - `list_series` recorta `q` (vacío → `None`) y lo pasa al repo.
- `src/models/series.rs`: la proyección del listado expone `episodes_count`
  (entero) y `last_episode_at` (texto nullable). El detalle (`GET /:id`) no
  cambia.

### Frontend (admin-ui)

- `src/pages/SeriesList.tsx`:
  - `PageHeader` se queda solo con `title` (sr-only); se retiran `description`
    y `extra`.
  - Fila de filtros: `Input` de título (nuevo, placeholder «Filtrar por
    título») + combos de tipo/estado + botón **Nueva serie** (trasladado),
    todos alineados en la misma fila (móvil: apilados como hoy).
  - Tabla: la columna **Episodios** pasa a mostrar el dato real y se añade
    **Último episodio** (fecha `es-ES` dd/mm/aaaa; «—» si `null`).
- `src/types/content.ts`: `Series` añade `episodes_count?: number` y
  `last_episode_at?: string | null`.
- `src/api/series.ts` + `src/hooks/useSeries.ts`: `listSeries` acepta `q`.
- `src/pages/SeriesList.test.tsx`: actualizar asserts (sin descripción, botón
  en la fila de filtros, input de título, columnas de episodios).

### Tests

- Backend (`tests/`):
  - Filtro por título (`q`) en `GET /api/admin/series` (coincidencia parcial,
    case-insensitive; combina con `type`/`status`).
  - `episodes_count` y `last_episode_at` en el listado (serie con episodios y
    serie sin episodios).
- Frontend: `SeriesList.test.tsx` (vitest + testing-library).

## Fuera de alcance

- `SeriesDetail` (el enriquecimiento es solo del listado).
- Servicio systemd/quadlet para producción (tema aparte del despliegue).