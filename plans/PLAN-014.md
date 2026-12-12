# PLAN-014 — Padding y espaciado coherentes en la vista de posts

- **Issue:** #51 (https://github.com/atareao/skribo/issues/51)
- **Change OpenSpec:** `openspec/changes/posts-page-spacing/` (delta sobre la capability `admin-theme`)
- **Rama:** `feature/posts-page-spacing`
- **Estado:** OpenSpec redactado — pendiente de aprobación para TDD
- **Docs:** `docs/admin-panel.md` (se amplía)

## Objetivo
Cerrar la excepción que dejó `admin-spacing` (PLAN-013 / #45): la vista de lista de posts debe compartir el mismo ritmo de padding y espaciado que el resto del panel.

## Diagnóstico (evidencia)
- `admin-ui/src/pages/Posts.tsx:168` → `<div style={{ padding: '2rem' }}>` duplica el padding del shell (`admin-ui/src/components/AdminLayout.tsx:184` → `Content padding: '1.5rem'`).
- Bloque de filtros con valores sueltos: `'0.5rem'`, `'1rem'`, `'1.5rem'`, `'300px'`.
- Incumple `openspec/specs/admin-theme/spec.md` → "Padding de página coherente" (Scenario: Sin doble padding) y "Espaciado consistente de los campos".
- Dashboard, Media y Settings no añaden padding de página propio; Posts es el único outlier.

## Alcance
- Eliminar el padding de página propio de `Posts.tsx` (apoyarse en el `Content` del shell).
- Migrar cabecera, filtros y paginación a tokens del tema (`theme.useToken()`).
- Cobertura de test del comportamiento en `admin-ui/src/pages/Posts.test.tsx`.

## No-goals
- No cambiar el backend/API ni el contrato de datos.
- No rediseñar la tabla ni la lógica de filtrado/búsqueda.
- No tocar otras vistas del panel.

## Metodología
Issue (#51) → change OpenSpec → spec (aprobada) → TDD RED→GREEN→REFACTOR → auditoría (`@react-reviewer`) → `openspec archive` → PR a `development`.

## Tareas
1. RED: tests que fijan "sin padding de página propio" y "espaciados por token" → `npx vitest run` en rojo.
2. GREEN: quitar `padding: '2rem'`; migrar cabecera/filtros/paginación a tokens; `npx vitest run` + `npx tsc --noEmit` verdes.
3. REFACTOR: `npm run lint` y `npm run build` verdes; sin valores sueltos residuales.
4. Cierre: auditoría `@react-reviewer`, `docs/admin-panel.md`, `openspec archive`.

## Criterios de aceptación
- La vista de posts no acumula padding por encima del shell (sin doble padding).
- Separaciones internas (cabecera, filtros, paginación) derivadas de tokens del tema.
- `npx vitest run`, `npx tsc --noEmit`, `npm run lint` verdes.
- `openspec validate posts-page-spacing` válido y change archivado tras aprobación.
