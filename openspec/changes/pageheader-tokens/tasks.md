# Tasks

## 1. RED — tests que fijan el comportamiento
- [ ] 1.1 Añadir test en `admin-ui/src/components/PageHeader.test.tsx` que renderice bajo `ConfigProvider` con tokens de espaciado sobrescritos y asierte las separaciones del contenedor raíz, la separación título/subtítulo y el gap de acciones contra esos tokens. Debe FALLAR ahora (usa rem hardcoded). `npx vitest run` → RED.

## 2. GREEN — implementación mínima
- [ ] 2.1 Migrar `PageHeader.tsx` a `theme.useToken()`: `marginBottom` → `marginLG`, `gap` → `marginSM`/`margin`, `h2 marginBottom` → `marginXXS`, gap de acciones → `marginXS`. Mismo aspecto (24/12/16/4/8 px).
- [ ] 2.2 `npx vitest run` y `npx tsc --noEmit` verdes.

## 3. REFACTOR — limpieza
- [ ] 3.1 `npm run lint` (0 problems) y `npm run build` verdes; sin `rem` residuales en `PageHeader.tsx`.

## 4. Cierre
- [ ] 4.1 Auditoría `@react-reviewer` y resolución de hallazgos.
- [ ] 4.2 `docs/admin-panel.md`.
- [ ] 4.3 `openspec validate pageheader-tokens` y `openspec archive pageheader-tokens`.
