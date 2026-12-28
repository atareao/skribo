# PLAN-035: Separar pestaña Sitio en General y SEO

- Issue: #104
- Rama: `feature/settings-split-site-tabs`
- Estado: archivado

## Objetivo
En `/admin/settings`, reemplazar la pestaña **Sitio** (que agrupa `general`+`seo`) por dos pestañas independientes al mismo nivel: **General** y **SEO**.

## Alcance
- Solo frontend `admin-ui` (definición de secciones + render + tests).
- Sin cambios de backend/API/BD: las categorías `general` y `seo` ya existen en la API de settings.

## Tareas (TDD)
1. [x] **RED** Actualizar tests para reflejar el nuevo contrato (`SettingsForm.test.tsx`, `Settings.test.tsx`).
2. [x] **RED** Ejecutar tests focalizados y confirmar fallo.
3. [x] **GREEN** Implementar split en `settings/sections.ts` (`site` → `general` + `seo`).
4. [x] **GREEN** Ejecutar tests focalizados + `npx tsc -b`.
5. [x] **VERIFY** `npx tsc -b` y tests focalizados en verde; `Settings.test.tsx` mantiene 2 fallos preexistentes de entorno (`document is not defined`, issue #91), no relacionados.
6. [ ] Docs: `docs/settings-split-site-tabs.md` (pendiente si se quiere documentar).
7. [ ] Commit/PR a `development` referenciando #104.
8. [x] Plan archivado (`PLAN-035-ARCHIVED.md`) y change `2026-12-22-settings-split-site-tabs` archivado.

## Criterios de aceptación
- Tabs visibles: General, SEO, Multimedia, Autenticación (OIDC), Integraciones, Contacto (+ custom). ✅
- General muestra campos de `general`; SEO muestra campos de `seo` (incl. `seo.robots_txt` textarea). ✅
- `npx tsc -b` en verde; tests del contrato en verde. ✅
