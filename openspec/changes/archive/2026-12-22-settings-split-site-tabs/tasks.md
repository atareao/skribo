# Tasks: settings-split-site-tabs

- [ ] 1. RED: actualizar `SettingsForm.test.tsx` y `Settings.test.tsx` al nuevo contrato (tabs General y SEO; sin tab Sitio).
- [ ] 2. RED: ejecutar tests focalizados y confirmar fallo.
- [ ] 3. GREEN: cambiar `settings/sections.ts` (split `site` -> `general` + `seo`).
- [ ] 4. GREEN: ejecutar tests focalizados + `npx tsc -b`.
- [ ] 5. VERIFY: `npx eslint src` + `npx vitest run` completos en verde.
- [ ] 6. Docs `docs/settings-split-site-tabs.md` + commit/PR (#104).
- [ ] 7. Archivar plan y change.