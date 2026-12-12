# PLAN-015 — PageHeader a tokens del tema

- **Issue:** #53 (https://github.com/atareao/skribo/issues/53)
- **Change OpenSpec:** `openspec/changes/pageheader-tokens/` (delta sobre la capability `admin-theme`)
- **Rama:** `refactor/pageheader-tokens`
- **Estado:** OpenSpec redactado — pendiente de aprobación para TDD
- **Docs:** `docs/admin-panel.md` (se amplía)

## Objetivo
Cerrar la última excepción de espaciado *hardcoded* del panel: el encabezado compartido `PageHeader` debe derivar sus separaciones de los tokens del tema.

## Diagnóstico (evidencia)
Detectado en la auditoría de #51 (hallazgo 3). `admin-ui/src/components/PageHeader.tsx` usa valores en `rem`:
- `marginBottom: '1.5rem'` (contenedor raíz)
- `gap: '0.75rem 1rem'` (row-gap/column-gap)
- `h2 margin: '0 0 0.25rem'`
- `gap: '0.5rem'` (contenedor de acciones `extra`)

Lo consumen `Dashboard`, `Posts`, `PostEditor`, `Media` y `Settings`. Incumple `openspec/specs/admin-theme/spec.md` ("Encabezados de página consistentes" / espaciado desde tokens).

## Alcance
- Migrar `PageHeader.tsx` a `theme.useToken()`: `marginLG`, `marginSM`, `margin`, `marginXXS`, `marginXS`.
- Cobertura de test en `admin-ui/src/components/PageHeader.test.tsx` (render bajo `ConfigProvider` con tokens sobrescritos).

## No-goals
- No cambiar la API/props de `PageHeader` ni los consumidores.
- No cambiar backend/API ni la estructura del encabezado (mismo DOM y accesibilidad).

## Metodología
Issue (#53) → change OpenSpec → spec (aprobada) → TDD RED→GREEN→REFACTOR → auditoría (`@react-reviewer`) → `openspec archive` → PR a `development`.

## Tareas
1. RED: test que renderiza bajo `ConfigProvider` con tokens sobrescritos y falla con rems hardcoded.
2. GREEN: migrar `PageHeader.tsx` a tokens; `npx vitest run` + `npx tsc --noEmit` verdes.
3. REFACTOR: `npm run lint` y `npm run build` verdes; sin `rem` residuales.
4. Cierre: auditoría `@react-reviewer`, `docs/admin-panel.md`, `openspec archive`.

## Criterios de aceptación
- `PageHeader` sin valores `rem` hardcoded; separaciones desde tokens; mismo aspecto (24/12/16/4/8 px).
- `npx vitest run`, `npx tsc --noEmit`, `npm run lint` verdes.
- `openspec validate pageheader-tokens` válido y change archivado tras aprobación.
