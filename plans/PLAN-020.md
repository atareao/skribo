# PLAN-020 — Refactor PostEditor (extraer secciones)

- **Issue:** #64 (https://github.com/atareao/skribo/issues/64)
- **Rama:** `refactor/post-editor-sections`
- **Estado:** pendiente de aprobación
- **Tipo:** refactor sin cambio de comportamiento (sin delta de spec funcional)

## Objetivo
Reducir `admin-ui/src/pages/PostEditor.tsx` (~1700 líneas) extrayendo secciones y lógica de draft, manteniendo comportamiento/accesibilidad y tests verdes.

## Alcance
- Extraer `admin-ui/src/components/post-editor/SeoSection.tsx` (meta*, og*, canonical, robots_noindex, focus_keyword, MediaPicker OG).
- Extraer `PodcastSection.tsx` y `SoftwareSection.tsx` (campos y validación visual ya existente; la validación de guardado permanece coherente).
- Extraer hook `usePostEditorDirty`/`useFormDirty` (o helper) para `baseline/currentDraftData/isDirty` + normalización/draft helpers, reduciendo el `useMemo` de dependencias.
- `PostEditor.tsx` orquesta estado y pasa props tipadas; sin cambiar rutas, payloads ni UX.

## No-goals
- No cambiar comportamiento, estilos ni contratos de API.
- No tocar backend.

## Metodología
Issue (#64) → refactor guiado por tests existentes (verde antes/después) → @react-reviewer → PR.

## Criterios de aceptación
- Tests existentes de `PostEditor.test.tsx` y `PostEditorUx.test.tsx` verdes (incl. guard SPA, SEO, podcast/software, medios).
- Sin regresiones de a11y (`htmlFor`/`id`, contadores, switch).
- `vitest`/`tsc`/`lint`/`build` verdes.