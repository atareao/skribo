# Proposal: Real Settings Integration Tests

## Why
Los endpoints `POST /api/admin/settings/test/*` hoy solo validan formato y devuelven
`ok:false` con un mensaje TODO, por lo que el escenario «Prueba de integración exitosa» de
`admin-settings` es inalcanzable y el usuario nunca recibe feedback real. Además, un secreto
no tocado se envía como máscara (`••••••••••••`) y el backend no sabe recuperar el valor real.

## What Changes
- Implementar **llamadas reales** con timeout (≈10 s) en los 6 endpoints de prueba:
  `matrix`, `valet`, `mastodon`, `opengist`, `umami` (HTTP) y `smtp` (lettre).
- Devolver `ok:true` cuando la verificación pasa; `ok:false` con mensaje claro cuando falla o expira.
- **Contrato de máscara**: si un campo secreto llega con la máscara exacta, usar el valor
  guardado en la BD (recuperado del `RuntimeConfig`) en lugar de la máscara.
- Tests deterministas sin red real (mock/servidor local) para los caminos ok/error/timeout.

## Impact
- Backend: `src/api.rs` (handlers `test_*`), posible dependencia HTTP directa (`reqwest`), uso de `lettre`.
- Cierra el follow-up de `docs/admin-panel.md` y el escenario de éxito de `admin-settings`.
- Sin cambios de contrato para el frontend (mismo `ApiResponse {ok,error?}`).
