# Proposal: Aviso de navegación SPA en editor (useBlocker)

## Why
El editor avisa en `beforeunload` y en el botón Cancelar, pero no bloquea la navegación SPA (menú/enlaces) cuando hay cambios sin guardar. `PostEditor` ya marca el pendiente: "SPA nav guard pendiente: requiere data router".

## What Changes
- Migrar de `BrowserRouter` (`main.tsx`/`App.tsx`) a data router (`createBrowserRouter` + `RouterProvider`) preservando todas las rutas (`/admin/*`, lazy Redirects, `AdminGate`/`AuthProvider`, fallback).
- En `PostEditor.tsx`, usar `useBlocker` (react-router-dom v7) cuando `isDirty` y mostrar confirmación para quedarse o descartar cambios; mantener `useUnsavedChangesWarning` (beforeunload).

## Capabilities
### Modified Capabilities
- `admin-posts`: el editor bloquea la navegación SPA con confirmación cuando hay cambios sucios.

## Impact
- `admin-ui/src/main.tsx`, `admin-ui/src/App.tsx` (o extracción de router), `admin-ui/src/pages/PostEditor.tsx`, tests de editor/routing.
- Sin cambios de backend.
