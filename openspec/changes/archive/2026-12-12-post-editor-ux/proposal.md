# Proposal: Rediseño UX del editor de posts

## Why
La vista «Editar Post» (`admin-ui/src/pages/PostEditor.tsx`) es un formulario largo en una sola columna donde el contenido es un `TextArea` de 12 filas con la vista previa debajo, sin barra de formato ni atajos, y con los ajustes (slug, estado, visibilidad, términos, imagen destacada y metadatos de podcast/software) mezclados en el flujo de escritura. Escribir así resulta poco práctico.

## What Changes
- **Layout de dos columnas**: columna principal (título + editor de contenido, alto de viewport, sticky) y **sidebar de ajustes** a la derecha. En móvil (<768px) → pestañas `Escribir / Ajustes`.
- **Editor Markdown con barra de herramientas** (H1/H2/H3, negrita, cursiva, enlace, lista, cita, código, imagen) y **atajos de teclado** (Ctrl/Cmd+B/I/K).
- **Vista dividida en vivo** (Editar | Previa | Dividido) con previsualización sincronizada.
- **Barra de acciones sticky** con Guardar/Publicar, indicador de cambios sin guardar y recuento de palabras.
- **Autoguardado local** del borrador en `localStorage`, recuperable al reabrir, con aviso de cambios sin guardar.

## Capabilities

### Modified Capabilities
- `admin-posts`: se añade al editor una disposición de dos columnas con sidebar, barra de herramientas y atajos de Markdown, vista dividida en vivo, barra de acciones sticky y autoguardado local del borrador. Se preservan los requisitos vigentes de CRUD, metadatos 1:1, sincronización de términos y manejo de errores (409/400/404).

## Impact
- `admin-ui/src/pages/PostEditor.tsx` (reescritura de layout e interacción).
- `admin-ui/src/components/MarkdownToolbar.tsx` (nuevo).
- `admin-ui/src/hooks/useDraftAutosave.ts` (nuevo: borrador local).
- `admin-ui/src/pages/PostEditor.test.tsx` (tests).
- `docs/admin-panel.md` (documentar el editor).
- Sin cambios en backend/API.