# Tasks

## 1. RED
- [x] 1.1 Test de routing/editor: con cambios sucios, intentar navegar dispara confirmación (useBlocker); confirmar "quedarse" mantiene ruta, "salir" navega. Sin cambios, navega directo.

## 2. GREEN
- [x] 2.1 Migrar a data router (`createBrowserRouter` + `RouterProvider`) manteniendo rutas.
- [x] 2.2 `PostEditor.tsx`: `useBlocker(isDirty)` + confirmación (Modal.confirm o equivalente) con proceed/reset; mantener `useUnsavedChangesWarning`.
- [x] 2.3 Gates: `npx vitest run`, `npx tsc --noEmit`, `npm run lint`, `npm run build`.

## 3. REFACTOR
- [x] 3.1 Extraer router a `router.tsx` si mejora claridad; mantener tests verdes.

## 4. Cierre
- [x] 4.1 @react-reviewer, actualizar HANDOFF/plan, archive.
