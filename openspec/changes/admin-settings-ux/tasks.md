# Tasks

## 1. Catálogo de etiquetas y tooltips
- [ ] 1.1 Crear `admin-ui/src/settings/catalog.ts` con el mapeo: por cada categoría (general, auth, mcp, media, matrix, valet, mastodon, opengist, umami, mail) un nombre legible; y por cada clave de setting (~39) una etiqueta amigable + tooltip; test unitario: toda clave conocida tiene etiqueta y tooltip no vacías.
- [ ] 1.2 Funciones de fallback `labelFor(key)` y `tooltipFor(key)` que devuelven la clave / cadena vacía cuando no hay entrada; test unitario.

## 2. Pestañas verticales
- [ ] 2.1 Sustituir el `Collapse` por `Tabs` con `tabPosition="left"` (escritorio) y `tabPosition="top"` en <768px (usa `Grid.useBreakpoint`); test RTL: seleccionar una categoría muestra sus campos y solo esos.
- [ ] 2.2 Conservar el botón «Guardar», los avisos y los botones de prueba de integración dentro de cada pestaña; tests existentes siguen verdes.

## 3. Orden y presentación
- [ ] 3.1 Ordenar alfabéticamente categorías y campos por etiqueta amigable; test RTL del orden de pestañas y del orden de campos.
- [ ] 3.2 Mostrar por campo la etiqueta amigable + icono de ayuda con `Tooltip`; test RTL: se muestra la etiqueta legible y el tooltip describe el campo.

## 4. Cierre
- [ ] 4.1 `npm run build`, `npm run lint`, `npx vitest run` verdes.
- [ ] 4.2 Auditoría `@react-reviewer` y resolución de hallazgos.
- [ ] 4.3 Documentar en `docs/admin-panel.md`.
