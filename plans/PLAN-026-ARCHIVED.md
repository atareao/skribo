# Admin UI/UX Improvements — Implementation Plan

## Objetivo

Mejorar la experiencia de usuario en el panel de administración de Skribo reorganizando controles, eliminando duplicados y simplificando vistas en las páginas de Posts, PostEditor, TemplateEdit y TemplateNew.

## Arquitectura

Cambios puramente de frontend en React/TypeScript con Ant Design. No requieren modificaciones en el backend Rust. Los cambios afectan componentes de página y toolbar existente.

## Tareas

### Tarea 1: Posts List View — Reorganizar botones y filtros

**Archivos:**
- Modificar: `admin-ui/src/pages/Posts.tsx`

- [ ] **Paso 1.1:** Mover botón "Nuevo" del `PageHeader.extra` a la barra de filtros
      - Eliminar `extra` del `PageHeader`
      - Añadir `Button` tipo primary con icono `PlusOutlined` al final de la fila de filtros (derecha)
      - Mantener `Search` input en su propia línea encima de los filtros
      - Usar `Space` o `Row`/`Col` para alinear: Select post_type | Select status | [Nuevo] a la derecha

- [ ] **Paso 1.2:** Verificar responsive en móvil (< 768px)
      - En móvil: filtros en columna, botón "Nuevo" a ancho completo debajo de selects
      - Probar que el search sigue en su propia línea

**Criterios de aceptación:**
- Botón "Nuevo" visible en la misma línea que los selects de filtro, alineado a la derecha
- Search input permanece en línea separada arriba
- Layout responsive funciona en móvil y escritorio
- Dark mode mantenido

---

### Tarea 2: Post Editor — Tabs en sidebar derecho, limpieza toolbar y vista

**Archivos:**
- Modificar: `admin-ui/src/pages/PostEditor.tsx`
- Modificar: `admin-ui/src/components/MarkdownToolbar.tsx` (solo verificación)

- [ ] **Paso 2.1:** Convertir secciones del sidebar derecho (desktop) a Tabs
      - Importar `Tabs` de Ant Design
      - Crear tabs: "Ajustes", "SEO", "Plantilla"
      - Mover contenido actual de "Ajustes" (post_type, status, visibility, dates, featured, template, series) a tab "Ajustes"
      - Mover campos SEO (meta_title, meta_description, canonical_url, og_image, og_type, twitter_card, noindex, nofollow) a tab "SEO"
      - Mover selector de plantilla personalizada y campos de template a tab "Plantilla"
      - Mantener `TabPane` con `key` únicos y `tab` props

- [ ] **Paso 2.2:** Eliminar botón "Insertar imagen" duplicado en headerRight del editor
      - En `PostEditor.tsx` ~línea 652: remover `Button` con icono `PictureOutlined` del `headerRight` del `ContentEditor`
      - Verificar que `MarkdownToolbar.tsx` mantiene su botón de imagen (🖼 icon) — no tocar
      - Confirmar que solo queda un botón de insertar imagen en la toolbar principal

- [ ] **Paso 2.3:** Simplificar modos de vista del editor: solo "Editar" y "Previa"
      - En tipo `EditorViewMode`: remover `'split'` → `type EditorViewMode = 'edit' | 'preview'`
      - En `Segmented` de la toolbar: cambiar `options` a `[{ label: 'Editar', value: 'edit' }, { label: 'Previa', value: 'preview' }]`
      - Actualizar `viewMode` state default a `'edit'`
      - Ajustar lógica de renderizado: solo dos ramas (edit / preview), eliminar rama split
      - Verificar que `handleViewModeChange` sigue funcionando

- [ ] **Paso 2.4:** Verificar responsive y dark mode
      - Tabs en sidebar: en móvil el sidebar es Drawer, tabs funcionan dentro
      - Toolbar sin botón duplicado se ve limpio
      - Segmented de 2 opciones cabe bien en móvil

**Criterios de aceptación:**
- Sidebar derecho muestra 3 tabs funcionales: Ajustes / SEO / Plantilla
- Solo un botón "Insertar imagen" en la toolbar principal (el de MarkdownToolbar)
- Selector de vista muestra solo "Editar" y "Previa"; modo dividido eliminado
- Cambio de tab y vista persiste durante la edición
- Dark mode y responsive intactos

---

### Tarea 3: Template Editor — Tabs código/preview

**Archivos:**
- Modificar: `admin-ui/src/pages/TemplateEdit.tsx`

- [ ] **Paso 3.1:** Convertir layout vertical actual a Tabs
      - Importar `Tabs` de Ant Design
      - Tab 1: "Código fuente" → contiene el `TextArea` actual con syntax highlighting
      - Tab 2: "Vista previa" → contiene el `iframe` que renderiza `previewHtml`
      - Mostrar tab "Vista previa" solo cuando `previewHtml` existe (condicional en render o disabled tab)
      - Mantener botón "Generar vista previa" en tab "Código fuente" (o en header de tabs)

- [ ] **Paso 3.2:** Ajustar estilos y responsive
      - Tabs ocupan ancho completo del contenedor
      - Iframe en preview tab: `height: calc(100vh - 200px)` o similar para llenar espacio
      - En móvil: tabs funcionan, textarea e iframe scrollables

- [ ] **Paso 3.3:** Verificar dark mode
      - Iframe preview hereda tema o se fuerza light/dark según preferencia
      - TextArea mantiene theme actual

**Criterios de aceptación:**
- Dos tabs: "Código fuente" y "Vista previa"
- Preview tab muestra iframe solo cuando hay previewHtml generado
- Generar preview desde tab código actualiza y permite cambiar a tab preview
- Responsive y dark mode OK

---

### Tarea 4: Template New — Tabs código/preview (starter template)

**Archivos:**
- Modificar: `admin-ui/src/pages/TemplateNew.tsx`

- [ ] **Paso 4.1:** Aplicar misma estructura de tabs que TemplateEdit
      - Tab "Código fuente": textarea con plantilla inicial (starter)
      - Tab "Vista previa": iframe que renderiza el starter template en tiempo real o al generar
      - Botón "Generar vista previa" en tab código

- [ ] **Paso 4.2:** Preview funcional con starter
      - Al cargar página, generar preview inicial del starter template
      - O permitir generar preview bajo demanda (botón)
      - Iframe muestra resultado

- [ ] **Paso 4.3:** Consistencia con TemplateEdit
      - Mismos keys de tabs, mismos estilos, mismo comportamiento responsive
      - Dark mode consistente

**Criterios de aceptación:**
- Misma UX que TemplateEdit: dos tabs, preview funcional
- Starter template se ve en preview al cargar o al clickear generar
- Consistencia visual y de comportamiento con TemplateEdit

---

## Orden de implementación recomendado

1. **Tarea 1** (Posts.tsx) — Cambio aislado, bajo riesgo
2. **Tarea 3** (TemplateEdit.tsx) — Nueva UI tabs, patrón reutilizable
3. **Tarea 4** (TemplateNew.tsx) — Reutiliza patrón de Tarea 3
4. **Tarea 2** (PostEditor.tsx + MarkdownToolbar.tsx) — Más compleja, toca sidebar, toolbar y view modes

## Verificación final

- [ ] Ejecutar `cd admin-ui && npm run build` — build exitoso sin errores TypeScript/ESLint
- [ ] Ejecutar `cargo build --release` — embed incluye admin-ui/dist actualizado
- [ ] Probar manualmente en navegador: Posts list, PostEditor, TemplateEdit, TemplateNew
- [ ] Verificar dark mode en todas las páginas modificadas
- [ ] Verificar responsive < 768px y > 768px
- [ ] Confirmar que no hay regresiones en funcionalidad existente (guardar post, preview, templates)

## Notas técnicas

- Usar `Tabs` de Ant Design v5 (`import { Tabs } from 'antd';`)
- Props recomendadas: `defaultActiveKey`, `onChange`, `items` array o `TabPane` children
- Para tabs condicionales (preview solo con contenido): usar `items` array filtrado o `forceRender={false}` en TabPane
- Mantener imports organizados y tipos TypeScript estrictos
- No añadir dependencias nuevas