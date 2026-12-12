# Tasks Checklist (TDD)

## settings-integrations (backend)
- [x] Añadir `reqwest` (0.12, rustls-tls/json) y **quitar** la dependencia `lettre`.
- [x] Helper HTTP con `timeout(Duration::from_secs(10))` y resolución de secretos enmascarados desde `RuntimeConfig`.
- [x] Implementar `test_matrix` real (envío a `/_matrix/client/v3/rooms/{room}/send/m.room.message` con bearer).
- [x] Implementar `test_valet` real (endpoint + api_key).
- [x] Implementar `test_mastodon` real (verificación de credenciales vía instance_url).
- [x] Implementar `test_opengist` real (instance_url + api_token).
- [x] Implementar `test_umami` real (script_url + website_id).
- [x] Reemplazar `SmtpSettings` por `MailSettings` (`enabled`, `api_url`, `api_key`, `from_email`, `from_name`) en `config/settings.rs` + `populate_config`.
- [x] Sustituir el grupo `smtp.*` por `mail.*` en `all_settings_meta`/`extract_config_value` (api_key como secreto).
- [x] Sustituir `test_smtp` por `test_mail`: `GET {api_url}/api/whoami` con Bearer (api_key resuelta por máscara); 2xx → ok:true.
- [x] Actualizar el router `/settings/test/*` (`smtp` → `mail`).
- [x] Tests deterministas sin red real (mock/servidor local) para ok/error/timeout y máscara.
- [x] `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check` en verde.

## settings-integrations (frontend)
- [x] `Settings.tsx`: reemplazar la categoría `smtp` por `mail` en `INTEGRATION_FIELDS` (campos `api_url`, `api_key`); el botón «Probar» apunta a `/settings/test/mail`.
- [x] Actualizar tests de `Settings.test.tsx` (categoría/campos de correo).
- [x] `npm run build && npm run lint && npx vitest run` en verde.

## docs
- [x] Actualizar `docs/admin-panel.md` (retirar el follow-up de integraciones reales; documentar apimail).
