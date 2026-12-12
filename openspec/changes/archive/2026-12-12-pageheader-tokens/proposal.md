# Proposal: PageHeader a tokens del tema

## Why
La auditoría de #51 (hallazgo 3) detectó que `admin-ui/src/components/PageHeader.tsx` — encabezado compartido por `Dashboard`, `Posts`, `PostEditor`, `Media` y `Settings` — aún usa espaciados *hardcoded* en `rem` (`marginBottom: '1.5rem'`, `gap: '0.75rem 1rem'`, `h2 margin '0 0 0.25rem'`, gap de acciones `'0.5rem'`). El resto del panel migró a tokens (`admin-spacing` / `posts-page-spacing`), así que el encabezado queda como único punto "medio tokenizado".

## What Changes
- `PageHeader` toma todas sus separaciones de `theme.useToken()` (`marginLG`, `marginSM`, `margin`, `marginXXS`, `marginXS`).
- Mismo aspecto visual que antes (24/12/16/4/8 px).

## Capabilities

### Modified Capabilities
- `admin-theme`: el componente de encabezado compartido pasa a derivar sus separaciones de los tokens del tema, cerrando la última excepción de espaciado *hardcoded* del panel.

## Impact
- `admin-ui/src/components/PageHeader.tsx` (+ test).
- Sin cambios en consumidores (la API del componente no cambia) ni en backend/API.
