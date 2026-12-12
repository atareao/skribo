# Tasks

## 1. Tema y tokens de marca
- [ ] 1.1 Crear `admin-ui/src/theme/tokens.ts` con los tokens de marca (color primario verde/teal, radios, tipografía, alturas) y los `components` de antd; verificar con `npx tsc -b`.
- [ ] 1.2 Envolver la app en `admin-ui/src/main.tsx` con el provider de tema que aplica los tokens; verificar con `npm run build`.

## 2. Modo claro/oscuro
- [ ] 2.1 Crear el contexto de tema (`admin-ui/src/theme/ThemeContext.tsx`) con estado claro/oscuro, lectura inicial de `localStorage` y `prefers-color-scheme` como sugerencia, y el `algorithm` correspondiente; test RTL: arranque en claro sin preferencia.
- [ ] 2.2 Añadir el conmutador en el shell; test RTL: alternar cambia el tema y persiste la preferencia; recarga restaura el modo oscuro.
- [ ] 2.3 Test: preferencia inválida en `localStorage` cae al valor por defecto (claro) sin romper.

## 3. Shell de navegación
- [ ] 3.1 Header con wordmark «Skribo» + icono y el conmutador de tema; test RTL.
- [ ] 3.2 Menú con iconos y resaltado de sección activa según la ruta; test RTL: en `/admin/posts` el ítem «Posts» está activo.
- [ ] 3.3 Dropdown de usuario (email + cerrar sesión) en el header; test RTL: pulsar «Cerrar sesión» invoca el logout.
- [ ] 3.4 Breadcrumbs de la sección actual; test RTL.

## 4. Encabezados y páginas
- [ ] 4.1 Crear `PageHeader` (título + acciones) reutilizable; test de render.
- [ ] 4.2 Aplicarlo a Dashboard, Posts, Medios y Settings con acciones alineadas; tests existentes siguen verdes.
- [ ] 4.3 Estados vacío/carga consistentes (skeleton/Empty) en las listas; test de estado vacío.

## 5. Login y Setup
- [ ] 5.1 Login con wordmark/icono y paleta de marca; test RTL del render.
- [ ] 5.2 Setup Wizard con la misma identidad; tests existentes verdes.

## 6. Accesibilidad y responsive
- [ ] 6.1 Verificar Drawer <768px / Sider ≥768px preservando `aria`; test RTL de breakpoint.
- [ ] 6.2 Comprobar contraste suficiente en ambos temas y foco visible.

## 7. Cierre
- [ ] 7.1 `npm run build`, `npm run lint`, `npx vitest run` verdes.
- [ ] 7.2 Auditoría `@react-reviewer` y resolución de hallazgos.
- [ ] 7.3 Documentar en `docs/admin-panel.md`.
