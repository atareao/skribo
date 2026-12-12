# Tasks

## 1. Componente FormField
- [ ] 1.1 Crear `admin-ui/src/components/FormField.tsx`: etiqueta (block, peso medio) + tooltip de ayuda opcional (icono accesible por teclado, color desde token) + control, con separación etiqueta↔control y entre campos desde `theme.useToken()`; preserva `htmlFor`/`id`. Test unitario (asociación etiqueta↔control, tooltip enfocable, espaciado por token).

## 2. Migración de campos
- [ ] 2.1 Migrar los campos de `Settings.tsx` a `FormField`; sustituir el color hardcodeado del icono de ayuda por token; tests verdes.
- [ ] 2.2 Migrar los campos de `PostEditor.tsx` (columna y metadatos del sidebar) a `FormField`; tests verdes.
- [ ] 2.3 Migrar los campos de `Media.tsx` a `FormField`; tests verdes.

## 3. Padding y ritmo
- [ ] 3.1 Unificar el padding de página (sin doble padding con el `Content` del shell) y el espaciado de secciones/cards; test/inspección.

## 4. Cierre
- [ ] 4.1 `npm run build`, `npm run lint` (0 problems), `npx vitest run` verdes.
- [ ] 4.2 Auditoría `@react-reviewer` y resolución de hallazgos.
- [ ] 4.3 Documentar en `docs/admin-panel.md`.