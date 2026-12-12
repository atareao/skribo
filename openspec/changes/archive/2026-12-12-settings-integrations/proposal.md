# Proposal: Real Settings Integration Tests

## Why
Los endpoints `POST /api/admin/settings/test/*` hoy solo validan formato y devuelven
`ok:false` con un mensaje TODO, por lo que el escenario «Prueba de integración exitosa» de
`admin-settings` es inalcanzable. Además, el correo se configura por SMTP directo (`lettre`),
pero Skribo debe enviar correo a través del servicio **apimail** (`/data/rust/apimail`), que
expone `POST /api/messages` protegido con `Authorization: Bearer <API_KEY>`.

## What Changes
- Implementar **llamadas reales** con timeout (≈10 s) en los endpoints de prueba HTTP:
  `matrix`, `valet`, `mastodon`, `opengist`, `umami`.
- **Correo vía API (apimail)**: sustituir el grupo de settings `smtp.*` por `mail.*`
  (`mail.enabled`, `mail.api_url`, `mail.api_key` [secreto], `mail.from_email`,
  `mail.from_name`). Eliminar la dependencia `lettre` y el handler `test/smtp`.
- Endpoint `POST /api/admin/settings/test/mail`: verifica URL + clave con
  `GET {api_url}/api/whoami` (Bearer); 2xx → `ok:true`.
- **Contrato de máscara**: si un campo secreto llega con la máscara exacta, usar el valor
  persistido en la BD (`RuntimeConfig`).
- Tests deterministas sin red real (mock/servidor local).

## Impact
- Backend: `src/api.rs` (handlers `test_*`, meta/extract de settings), `src/config/settings.rs`
  (`SmtpSettings` → `MailSettings`, `populate_config`), `Cargo.toml` (quitar `lettre`, añadir `reqwest`).
- Frontend: `admin-ui/src/pages/Settings.tsx` (categoría `smtp` → `mail`, campos del botón «Probar»).
- Cierra el follow-up de `docs/admin-panel.md` y el escenario de éxito de `admin-settings`.
