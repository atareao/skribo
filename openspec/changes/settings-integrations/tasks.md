# Tasks Checklist (TDD)

## settings-integrations (backend)
- [ ] Añadir dependencia HTTP directa si falta (`reqwest` con features de timeout/tls) o reutilizar el cliente existente.
- [ ] Definir helper de prueba con timeout reutilizable y cliente HTTP con `timeout(Duration::from_secs(10))`.
- [ ] Resolver secretos enmascarados: si un campo secreto llega con la máscara exacta, recuperar el valor persistido del `RuntimeConfig`.
- [ ] Implementar `test_matrix` real (envío a `/_matrix/client/v3/rooms/{room}/send/m.room.message` con bearer).
- [ ] Implementar `test_valet` real (endpoint + api_key).
- [ ] Implementar `test_mastodon` real (verificación de credenciales vía instance_url).
- [ ] Implementar `test_opengist` real (instance_url + api_token).
- [ ] Implementar `test_umami` real (script_url + website_id).
- [ ] Implementar `test_smtp` real con `lettre` (conexión/autenticación) + timeout.
- [ ] Devolver `{ok:true}` en éxito y `{ok:false,error}` en fallo/timeout en los 6 endpoints.
- [ ] Tests deterministas sin red real (mock/servidor local) para ok/error/timeout y máscara.
- [ ] `cargo test && cargo clippy --all-targets -- -D warnings && cargo fmt --check` en verde.

## docs
- [ ] Actualizar `docs/admin-panel.md` (retirar el follow-up de integraciones reales).
