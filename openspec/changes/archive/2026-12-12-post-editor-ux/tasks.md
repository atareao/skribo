# Tasks

## 1. Autoguardado local (draft)
- [x] 1.1 Crear `admin-ui/src/hooks/useDraftAutosave.ts`: lee/escribe borrador de `localStorage` con clave `skribo-post-draft:<id|new>`, `try/catch`, y lo limpia (`removeDraft`) al guardar; tests unitarios (guarda, recupera, descarta, tolera `localStorage` no disponible).
- [x] 1.2 Conectar el hook al editor: restaurar borrador al abrir, aviso de cambios sin guardar, limpiar tras guardar OK; test RTL.

## 2. Layout dos columnas + sidebar
- [x] 2.1 Reestructurar `PostEditor.tsx`: columna principal (título + contenido) y sidebar de ajustes (slug, tipo, estado, visibilidad, imagen destacada, términos, metadatos condicionales); <768px pestañas «Escribir/Ajustes»; test RTL (escritorio sidebar, móvil pestañas).
- [x] 2.2 Eliminar el doble padding con el shell; conservar `htmlFor`/`id`, validaciones y errores 400/409/404; tests existentes verdes.

## 3. Editor Markdown (toolbar, atajos, vista dividida)
- [x] 3.1 Crear `admin-ui/src/components/MarkdownToolbar.tsx` (H1/H2/H3, negrita, cursiva, enlace, lista, cita, código, imagen) que actúe sobre la selección del textarea; test unitario de inserción.
- [x] 3.2 Atajos Ctrl/Cmd+B/I/K sobre el textarea; test RTL.
- [x] 3.3 Vista «Editar | Previa | Dividido» con previsualización en vivo; test RTL.

## 4. Barra de acciones sticky
- [x] 4.1 Barra fija con Guardar/Publicar, indicador de cambios sin guardar y recuento de palabras; test RTL de indicador y recuento.

## 5. Cierre
- [x] 5.1 `npm run build`, `npm run lint` (0 problems), `npx vitest run` verdes.
- [x] 5.2 Auditoría `@react-reviewer` y resolución de hallazgos.
- [x] 5.3 Documentar el editor en `docs/admin-panel.md`.