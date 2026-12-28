# Design: series-template-cascade

## Contexto

El render público de episodios está hoy unificado en una plantilla (`episode.html`) con un único override seleccionable (`detail.html`). La tabla `episodes` tiene `template_name TEXT NOT NULL DEFAULT 'episode.html'`, y la allowlist vive en `src/public/templates.rs`:

```rust
pub const SELECTABLE_DETAIL_TEMPLATES: &[&str] = &["detail.html"];
```

`TemplateStore::is_selectable` (en `src/content/templates.rs`) amplía ese subconjunto con las plantillas ad-hoc existentes en BD, y expone el booleano `selectable` en `TemplateSummary`/`TemplateDetail` para que la UI no hardcodee nombres.

El modelo de series ya discrimina por `series.type` (`SeriesType`: `post`, `podcast`, `show`) y cada tipo tiene una maquetación pública natural distinta. La landing de serie siempre usa `series.html`. El usuario pidió (issue #116) poder elegir plantilla de landing por serie, plantilla por defecto de episodios por serie y defaults automáticos por tipo de serie.

Restricciones del repo que condicionan el diseño:
- SQLite no permite quitar `NOT NULL` ni un `DEFAULT` con `ALTER TABLE`: la única vía es reconstruir la tabla (patrón ya usado en `20261224000000_episodes_nullable_series_id`).
- `episodes` tiene triggers FTS (`episodes_fts_insert/delete/update`) e índices que hay que recrear tras el `DROP TABLE`.
- Las plantillas se incrustan con `rust-embed`: añadir embebidas es cambio de código, no de BD.
- El admin es SPA React servida por el mismo binario: un cambio de contrato JSON debe ir acompañado del frontend en la misma release.

## Decisión

### 1. Cascada de plantilla de episodio (3 niveles + fallbacks)

En `render_episode_detail`, resolución en este orden:

| Nivel | Origen | Condición |
|---|---|---|
| 1 | `episode.template` | no vacío |
| 2 | `series.episode_template` | no vacío (solo si hay serie) |
| 3 | default por `series.type` | `post.html` \| `podcast.html` \| `show.html` |

Fallback de render si la plantilla pedida no existe o falla al compilar/renderizar: **default del tipo** → **`episode.html`**. Episodio sin serie (`series_id` NULL): sin nivel 2 ni 3 por tipo, se usa directamente `episode.html`.

La cascada vive en el handler (o en un helper puro testeable junto a él), no en SQL: la resolución depende de tres filas y de la disponibilidad real de la plantilla en el entorno MiniJinja.

### 2. Seleccionables por campo

Dos conjuntos distintos, porque «plantilla de landing» y «plantilla de episodio» no son intercambiables:

- **Episodio** (`episode.template`, `series.episode_template`): `{post.html, podcast.html, show.html, detail.html}` ∪ ad-hoc existentes en BD.
- **Landing de serie** (`series.template`): `{series.html}` ∪ ad-hoc existentes en BD.

`episode.html` deja de ser seleccionable: se conserva como único fallback de render y no debe poder fijarse explícitamente (si se pudiera, la cascada por tipo nunca se activaría para esos registros). `base`, `home`, `search`, `series`, `page`, `contact`, `404` no son seleccionables para episodio.

En la API de plantillas esto se refleja con dos flags: `selectable` (episodio) y `selectable_series` (landing), ambos incluyendo ad-hoc.

### 3. Semántica NULL = automático

`episodes.template` es nullable **sin default**. NULL y cadena vacía significan lo mismo («automático») en la lectura; en escritura se normalizan a NULL. Esto hace que los 3.156 episodios existentes queden bajo control de la cascada sin intervención manual, y que la importación WXR (que no asigna plantilla) produzca automáticamente el comportamiento correcto.

`series.template` es `NOT NULL DEFAULT 'series.html'`: toda serie siempre tiene landing explícita, lo que simplifica el render (no hay rama NULL).

### 4. Reconstrucción de tabla en la migración

`20261226000000_template_cascade.up.sql`:
1. `ALTER TABLE series ADD COLUMN template TEXT NOT NULL DEFAULT 'series.html'`.
2. `ALTER TABLE series ADD COLUMN episode_template TEXT` (nullable).
3. Crear `episodes_new` con todas las columnas actuales pero `template TEXT` nullable sin default (sustituye a `template_name`).
4. Copiar datos, convirtiendo `'episode.html'` → NULL y conservando cualquier otro valor (`detail.html`, ad-hoc).
5. `DROP TABLE episodes`; `ALTER TABLE episodes_new RENAME TO episodes`.
6. Recrear `idx_episodes_series_status_pub`, `idx_episodes_season` y los triggers `episodes_fts_insert/delete/update`.

La down migration revierte: reconstruye `episodes` con `template_name TEXT NOT NULL DEFAULT 'episode.html'` (mapeando NULL → `'episode.html'`) y borra las dos columnas de `series` (reconstruyendo `series` también, ya que SQLite no admite `DROP COLUMN` en versiones antiguas).

## Alternativas consideradas y rechazadas

### A. Exención por tipo de serie en la validación

Aceptar `episode.html` como valor válido solo para series de cierto tipo, o validar «la plantilla pedida es válida para el tipo de esta serie». Rechazada: la validación pasaría a depender del registro destino (y de su tipo), lo que rompe la regla simple «lo seleccionable es seleccionable» y hace imposible testearla de forma aislada. Además contradice el objetivo: si `episode.html` fuera fijable, la cascada por tipo quedaría muerta en los registros que la usan.

### B. Mantener `template_name` en el JSON del admin

Rechazada por coherencia: el concepto es «plantilla opcional», y un `String` obligatorio no puede expresar NULL = automático sin inventar centinelas (`""`, `"auto"`). Renombrar a `template: Option<String>` alinea con `pages.template` y elimina la ambigüedad. El coste (breaking change en el contrato) es asumible porque el admin se sirve desde el mismo binario y se actualiza en la misma release.

### C. Mantener `DEFAULT 'episode.html'` y no migrar a NULL

Rechazada: dejaría los 3.156 episodios existentes con una plantilla fijada explícitamente, de modo que la cascada por tipo nunca se aplicaría a datos reales. Habría que escribir una migración posterior igual de invasiva para limpiarlos. Mejor hacerlo en la misma migración, que ya es invasiva por el renombrado.

### D. Renombrar la columna sin reconstruir la tabla

Rechazada: SQLite no permite quitar `NOT NULL` ni el `DEFAULT` con `ALTER TABLE`. Un simple `RENAME COLUMN template_name TO template` dejaría la restricción y el default que precisamente queremos eliminar. La reconstrucción es el patrón ya establecido en este repo (`20261224000000`).

### E. Tres plantillas separadas por tipo vs. una sola parametrizada

Rechazada la variante «un único `episode.html` con bloques `{% if series.type == ... %}`»: duplicaría lógica de presentación en MiniJinja, empeoraría el editor de plantillas (cada cambio toca todas las series) y contradice el modelo del producto, donde cada tipo tiene su plantilla seleccionable.

## Consecuencias

**Positivas**
- Cada tipo de serie tiene maquetación propia sin intervención manual ni plantillas ad-hoc.
- El override puntual sigue disponible (`episode.template`, `series.episode_template`), y la landing también (`series.template`).
- «Automático» es representable en BD y en JSON; los datos importados y los existentes se comportan bien por defecto.

**Negativas / coste**
- **Breaking change en JSON**: `Episode.template_name: String` → `template: Option<String>`. Todo consumidor (admin-ui, MCP si expone episodios) debe actualizarse en la misma release.
- Migración invasiva sobre una tabla con triggers FTS: requiere recrear índices y triggers, y probar la reversión.
- Dos conjuntos seleccionables implican dos flags en la API de plantillas y dos ramas de validación; más superficie que un único `is_selectable`.

## Riesgos

1. **Pérdida de datos en la migración.** El `INSERT ... SELECT` debe cubrir todas las columnas (24 hoy). Mitigación: test de integración que siembra una BD con episodios que tengan `'episode.html'`, `'detail.html'` y ad-hoc, aplica la migración y verifica conteos, valores y unicidad.
2. **Triggers FTS no recreados.** Si el `DROP TABLE` elimina los triggers y no se recrean, la búsqueda deja de sincronizar silenciosamente. Mitigación: test que inserta/actualiza/borra un episodio tras migrar y comprueba `episodes_fts`.
3. **Plantilla pedida inexistente en runtime.** Un override borrado o una embebida ausente no debe producir 500. Mitigación: fallback explícito (default del tipo → `episode.html`) con `warn!`, cubierto por test.
4. **Autocompletado / borrado de ad-hoc.** Una plantilla ad-hoc seleccionable que se borra deja referencias colgando en `episodes.template` y `series.episode_template`. El render ya cae por la cascada, pero el valor queda obsoleto en BD y la UI lo mostraría como «plantilla inexistente». Mitigación aceptada: el render es resiliente (fallback) y se documenta; una limpieza periódica de referencias muertas queda fuera de alcance (follow-up).
5. **`episode.html` huérfano.** Al no ser seleccionable, si alguien lo tenía fijado explícitamente la migración lo convierte a NULL y ese episodio pasa a la cascada por tipo: cambio visible de maquetación para ese registro. Asumido y deseado (es el objetivo del feature), pero conviene mencionarlo en las notas de release.
6. **Frontend desincronizado.** Si `admin-ui` no se actualiza, el editor de episodios envía/lee `template_name` y la plantilla deja de ser editable. Mitigación: Fase 4 obligatoria en el mismo PR.