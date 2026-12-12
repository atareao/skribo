# Proposal: Tema profesional del panel admin (verde/teal, claro/oscuro)

## Why
El panel `/admin` usa Ant Design v6 con la configuración por defecto: sin tokens de marca, header sin identidad, menú sin iconos y encabezados de página inconsistentes (`h2` sueltos). Funciona, pero no proyecta una imagen de back-office profesional y no ofrece modo oscuro.

## What Changes
- Sistema de **tokens de marca verde/teal** centralizado en `admin-ui/src/theme/` y aplicado vía `ConfigProvider theme` de antd (tokens globales + `components`), con `algorithm` claro/oscuro.
- **Modo claro/oscuro conmutable** en el shell, persistido en `localStorage` y restaurado en cargas posteriores (claro por defecto; `prefers-color-scheme` como sugerencia inicial).
- **Shell de navegación** rediseñado: header con wordmark «Skribo» + icono, menú con iconos y resaltado de sección activa, dropdown de usuario (email + cerrar sesión), breadcrumbs y footer.
- **Encabezados de página consistentes** mediante un componente `PageHeader` común (título + acciones) y patrones de tarjeta, estado vacío y estado de carga.
- **Login y Setup Wizard** con identidad de marca (wordmark/icono y paleta verde/teal).
- **Mobile-First** afinado (Drawer <768px, Sider en escritorio) y **accesibilidad** (contraste, foco visible, `aria`).

## Capabilities

### New Capabilities
- `admin-theme`: sistema de diseño (tokens de marca), conmutador de modo claro/oscuro y shell/encabezados consistentes del panel de administración.

### Modified Capabilities
- (ninguna)

## Impact
- `admin-ui/src/theme/` (nuevo: tokens y contexto de tema).
- `admin-ui/src/main.tsx`, `admin-ui/src/components/AdminLayout.tsx`, `admin-ui/src/pages/*` (encabezados y branding), `admin-ui/src/pages/Login.tsx`, `admin-ui/src/pages/SetupWizard.tsx`.
- Sin cambios en backend/Rust ni en la API.
- `docs/admin-panel.md` (documentación del tema y del modo oscuro).
- No-goals: lógica de negocio, endpoints nuevos, i18n.
