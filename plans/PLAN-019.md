# PLAN-019 — Bloqueo de navegación SPA en editor (useBlocker)

- **Issue:** #62 (https://github.com/atareao/skribo/issues/62)
- **Change OpenSpec:** `openspec/changes/editor-spa-nav-guard/` (delta sobre `admin-posts`)
- **Rama:** `feature/editor-spa-nav-guard`
- **Estado:** spec redactada — pendiente de aprobación para TDD

## Objetivo
Bloquear la navegación SPA cuando el editor tiene cambios sin guardar (`isDirty`), usando `useBlocker` (react-router-dom v7, data router). Mantener `beforeunload`.

## Estado actual
- Router: `BrowserRouter` en `main.tsx`, `<Routes>` en `App.tsx`.
- `PostEditor.tsx`: `isDirty` calculado; `useUnsavedChangesWarning(isDirty)` solo maneja `beforeunload`; `handleCancel` confirma con `window.confirm`. Comentario: "SPA nav guard pendiente: requiere data router".

## Alcance
- Migrar a data router (`createBrowserRouter` + `RouterProvider`) preservando rutas/guards/lazy.
- `useBlocker(isDirty)` en `PostEditor` + confirmación quedarse/salir.
- Mantener `beforeunload`.

## Metodología
Issue (#62) → spec (aprobada) → TDD RED→GREEN→REFACTOR → @react-reviewer → archive → PR.

## Criterios de aceptación
- Con cambios sucios, navegación SPA pide confirmación (quedarse/salir).
- Sin cambios, navegación normal.
- `beforeunload` preservado.
- vitest/tsc/lint/build verdes.