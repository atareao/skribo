# Proposal: settings-split-site-tabs

## Intent
Simplificar la navegación de `/admin/settings` separando la pestaña "Sitio" (que mezcla General y SEO) en dos pestañas independientes al mismo nivel.

## Scope
- Frontend `admin-ui`: redefinir `SETTINGS_SECTIONS` para exponer `general` y `seo` como tabs de primer nivel.
- Actualizar tests de `SettingsForm` y `Settings` para el nuevo contrato de pestañas.
- Sin cambios de backend, API ni base de datos.

## Impact
- UX: el usuario accede a General y SEO directamente desde la barra de tabs.
- Sin breaking changes de API/BD; las categorías de settings siguen siendo `general` y `seo`.

## Risks
- Tests existentes que buscan la etiqueta "Sitio" fallarán hasta actualizarse (esperado, cubierto por TDD).