# Tasks

## 1. RED — tests que fijan el comportamiento
- [ ] 1.1 Añadir test en `admin-ui/src/pages/Posts.test.tsx` que falle mientras la vista aplique un padding de página propio (assert de que el contenedor raíz no impone `padding` por encima del shell). Ejecutar `npx vitest run` → RED.
- [ ] 1.2 Añadir test que falle mientras los espaciados de la zona de filtros/cabecera usen valores sueltos, verificando el uso de tokens. Ejecutar → RED.

## 2. GREEN — implementación mínima
- [ ] 2.1 Eliminar el `padding: '2rem'` del contenedor raíz de `Posts.tsx` (apoyarse en el `Content` del shell).
- [ ] 2.2 Migrar cabecera/filtros/paginación a tokens del tema (`theme.useToken()`), apoyándose en `PageHeader` y componentes antd (`Flex`/`Space`) con gaps por token.
- [ ] 2.3 `npx vitest run` y `npx tsc --noEmit` verdes.

## 3. REFACTOR — limpieza
- [ ] 3.1 `npm run lint` (0 problems) y `npm run build` verdes; sin valores sueltos residuales en la vista.

## 4. Cierre
- [ ] 4.1 Auditoría `@react-reviewer` y resolución de hallazgos.
- [ ] 4.2 Documentar en `docs/admin-panel.md`.
- [ ] 4.3 `openspec validate posts-page-spacing` y `openspec archive posts-page-spacing`.
