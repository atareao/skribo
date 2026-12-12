# Proposal: Espaciado consistente de campos en el panel

## Why
En el panel `/admin` las etiquetas aparecen pegadas a sus controles y el espaciado vertical entre campos es irregular: cada página compone los campos a mano (`<div style={{ marginBottom: '1rem' }}><label htmlFor=…>…</label><Input/></div>`) sin un ritmo común. Además hay colores *hardcodeados* (p. ej. el icono de ayuda `rgba(0,0,0,0.45)`) que no se adaptan al modo oscuro.

## What Changes
- Nuevo **componente compartido `FormField`** (etiqueta + tooltip de ayuda opcional + control) que aplica un espaciado consistente desde tokens del tema (`theme.useToken()`): separación etiqueta↔control y separación entre campos.
- **Ritmo de espaciado unificado** en `Settings`, `PostEditor` (columna y sidebar) y `Media`; sin *doble padding* respecto al `Content` del shell.
- Sustituir colores hardcodeados (icono de ayuda, textos secundarios) por tokens del tema.

## Capabilities

### Modified Capabilities
- `admin-theme`: se añade un ritmo de espaciado unificado para los campos (etiqueta↔control y entre campos) mediante un componente compartido y tokens del tema, y se sustituyen colores hardcodeados por tokens. Se preservan el tema claro/oscuro, el shell y `PageHeader`.

## Impact
- `admin-ui/src/components/FormField.tsx` (+ test) — nuevo.
- `admin-ui/src/pages/Settings.tsx`, `admin-ui/src/pages/PostEditor.tsx`, `admin-ui/src/pages/Media.tsx` — migración de campos.
- Tests de esas páginas (ajustes si hace falta).
- `docs/admin-panel.md`.
- Sin cambios en backend/API.