# Paridad atareao.es — página de contactar (`/contactar/`)

> Lote cerrado 2026-12-31. PR #157 (merge `e4387e8`, rama `feature/contacto-parity` conservada).
> Prod: PID 1356659 en `:18080`. Backup previo: `/data/backups/skribo-pre-contacto-parity-20261231-181718.db`.
>
> **Rework 2026-12-31** (post-revisión del usuario): envío migrado de webhook/SMTP a **Valet**
> (reutilizando `valet.endpoint`/`valet.api_key`), **eliminada** la configuración dedicada de contacto,
> y **card** envolviendo el formulario (paridad con el `article` real de atareao.es).

## Qué es

El formulario nativo de contacto de skribo se mueve de `/contacto/` a **`/contactar/`** con paridad
visual y funcional con el real de atareao.es (plugin *atareao-functionality*). La ruta legacy
`/contacto/` redirige **301 Moved Permanently** a `/contactar/` para preservar URLs y SEO (requisito
duño del proyecto). La ruta `/contactar/` hace **sombra** a la página importada de WP con ese slug
(mismo patrón que ya existía: el handler explícito gana a la ruta genérica `/{slug}/` de pages).

Alcance aprobado por el usuario: **A1** (ruta `/contactar/` + 301 legacy), **B1** (paridad total del
form real), **C1** (captcha aritmética), **D2** (envío vía webhook, URL configurable después).

## Ficheros implicados

| Fichero | Qué |
|---|---|
| `src/public/contact.rs` | Rutas, `ContactForm`, captcha HMAC, `ValetSender`, rate-limit. |
| `src/config/settings.rs` / `src/api.rs` | **Rework**: eliminado `ContactSettings` + catálogo/getters/validador de contacto. |
| `templates/contact.html` | Markup de paridad (clases reales `atareao-contact-wrapper` / `atareao-contact-form`). |
| `static/css/site.css` | Port del bloque «Contact Page Styles» del theme real + card `.contact-page` (paridad `article` real). |
| `tests/contact_handler.rs` | 12 casos (reescrito en el lote; el rework eliminó el de SMTP). |
| `tests/public_series_episode.rs` | Test de sombra de la ruta sobre la página importada `contactar`. |
| `openspec/specs/contact_page/spec.md` | Spec actualizada al nuevo contrato. |

## Cómo funciona

### Rutas
- `GET /contactar/` → renderiza el formulario (captcha fresca en cada GET).
- `POST /contactar/` → procesa el envío.
- `GET`/`POST /contacto/` → **301** a `/contactar/` (handler `contacto_legacy`, 301 a mano).

### Formulario (paridad real)
- Campo combinado **`contact_name_email`** (label «Nombre o Email», `type=text`, max 254).
- **`contact_content`** (label «Contenido», `textarea rows=6`, 10–5000 caracteres).
- Honeypot **`atareao_website`** (oculto fuera de pantalla, `aria-hidden`).
- Captcha: pregunta «¿Cuanto es A + B?» + `atareao_captcha_answer` (`type=number`).
- Botón «Enviar» centrado. Wrapper `entry-content atareao-contact-wrapper`.
- Se conserva el typo real «¿Cuanto es…» por paridad literal.

### Captcha aritmética firmada (stateless)
- En el GET se generan dos operandos aleatorios `a, b ∈ 1..=10` (`ring::rand::SystemRandom`) y una
  firma `sig = HMAC-SHA256(auth.session_secret, "{a}|{b}")` en hex (64 chars), emitida como campos
  ocultos `atareao_captcha_a/b/sig`.
- En el POST se verifica: (1) la firma recalculada coincide con la enviada (**comparación en tiempo
  constante**, helper `ct_eq`), y (2) `atareao_captcha_answer == a + b`.
- **Stateless**: la firma depende solo de `(a, b, secreto)`, no hay estado en servidor; el mismo par
  es reutilizable (el rate-limit acota el reuso). El secreto es `auth.session_secret` (ya existe en la
  BD; en prod lo genera el Setup Wizard).

### Flujo del POST (orden)
1. **Honeypot**: `atareao_website` no vacío → 303 `/contactar/?sent=1` (éxito silencioso; sin rate-limit, sin envío).
2. **Captcha**: firma inválida o respuesta errónea → 303 `/contactar/?error=captcha`.
3. **Validación**: `contact_name_email` 1–254, `contact_content` 10–5000 → form: 303 `/contactar/?error=validation`; fetch (`Accept: application/json`): 400 `{ok:false, errors:{…}}`.
4. **Rate-limit**: 5 envíos/hora por `ip_hash` (SHA256 de la IP, respeta `TRUST_PROXY`) → 429.
5. **Envío** vía Valet (o 500 genérico si Valet no está configurado).

### Envío (vía Valet)
- **Valet**: `POST {valet.endpoint}/api/notifications` con `Authorization: Bearer {valet.api_key}`
  (reutiliza la config de Valet; requiere `valet.enabled` activo). Payload: `title` («Contacto:
  {contact_name_email}»), `message` (contenido, truncado defensivamente a 4096 bytes en un límite de
  carácter UTF-8), `origin`/`author` («skribo»), `level` («info»), `metadata` (`name_email`,
  `ip_hash`). El mensaje queda en el **inbox de Valet** (skribo NO lo persiste).
- **Sin config** (`valet.enabled` false o faltan endpoint/api_key): 500 «Servicio no disponible
  temporalmente» (no filtra detalles).

### 301 legacy
`Redirect::permanent` de axum 0.8 emite **308**, no 301. Para SEO (transferir link-equity de una
página movida) se construye el **301 a mano** (`StatusCode::MOVED_PERMANENTLY` + header `location`),
siguiendo el helper `permanent_redirect` de `handlers.rs`.

## Decisiones y desviaciones
- **301 a mano** en vez de `Redirect::permanent` (que daría 308). Motivo: SEO.
- **Secreto HMAC = `auth.session_secret`**: se reutiliza el secreto de sesión existente (no se añade
  config nueva, coherente con «cero ficheros de configuración»). Si estuviera vacío (instalación
  previa al Setup Wizard) la firma seguiría siendo determinista pero débil; en prod no ocurre.
- **Se omiten los campos ocultos internos de WP** (`atareao_contact_nonce`, `_wp_http_referer`,
  `atareao_contact_form`, `atareao_form_time`): la paridad cubre el markup visible; las protecciones
  de skribo (rate-limit + honeypot + captcha firmada) equivalen o superan a las del plugin.
- **`ct_eq` propio** en vez de `ring::constant_time::verify_slices_are_equal` (deprecado en ring 0.17;
  habría fallado el gate `clippy -D warnings`).
- **CSS light = paleta real literal** (`#0073aa`, `#c3cfe2`, `#f7fafd`, feedback verde/rojo); dark
  adaptado a la paleta del tema con `[data-theme="dark"]` (mismo patrón que el resto de `site.css`).

## Variables / configuración
- **Valet** (reutilizada; Ajustes → Integraciones): `valet.enabled` (activar), `valet.endpoint` (URL de
  Valet), `valet.api_key` (token de ingest, **secreto**). **Pendiente de configurar** para que el envío
  funcione (prod aún no lo tiene).
- `auth.session_secret` — secreto HMAC de la captcha (lo gestiona el Setup Wizard; no se toca a mano).
- **Eliminada** la configuración dedicada de contacto (`contact_webhook_url`, `contact_email_to`,
  `smtp_host/port/user/pass/from`): el envío usa exclusivamente Valet (no tenía uso mantarla).

## Tests
- `tests/contact_handler.rs` (12): form real (marcadores + captcha 64-hex), `?sent=1`, `?error=captcha`,
  301 legacy (GET+POST), envío válido (sender capturado), captcha incorrecta, firma adulterada,
  honeypot (7 intentos + envío legítimo posterior), rate-limit 429, validación (form 303 + JSON 400),
  error del sender → 500, sin config (Valet desactivado) → 500. *(El test de SMTP se eliminó con el rework.)*
- `tests/public_series_episode.rs::contact_route_shadows_page_with_slug_contactar`: la ruta `/contactar/`
  gana a la página importada + 301 legacy.
- Suite completa en verde; `cargo fmt --check` y `cargo clippy --all-targets -- -D warnings` limpios.

## Pendiente
- ⚠️ **Configurar Valet** (`valet.enabled` + `valet.endpoint` + `valet.api_key`, en Ajustes →
  Integraciones) para que el envío funcione. Hasta entonces un POST válido devuelve 500 «Servicio no
  disponible temporalmente» (prod aún no tiene Valet configurado). El render del form y el 301 siguen
  funcionando con normalidad.
- **Follow-up admin-ui** (cosmético, oculto): quedan refs muertas a la categoría `contact` en
  `admin-ui/src/settings/sections.ts` y `SettingsForm.test.tsx`. La pestaña «Contacto» se oculta sola
  (el backend ya no emite esa categoría); limpiarlo exigiria rebuild del dist.
- Go-live pendiente (recordatorio global): `general.site_url` → `https://atareao.es`; re-sync WXR de
  2 episodios; #147 (tools/tutoriales); #155 (re-importación WXR con `seo_description`/`excerpt`).

## Despliegue
- PR #157 → merge `e4387e8` a `development` (`--merge --delete-branch=false`).
- Backup BD: `/data/backups/skribo-pre-contacto-parity-20261231-181718.db` (181 MB).
- `cargo build --release` (2m05s; `admin-ui/dist` presente).
- Verify fría `:18081` (PID 1332213, limpiada tras verify): `/contactar/` 200 + marcadores, `/contacto/` 301, regresión `/`//`/podcast/` 200.
- Swap prod: matado PID 1112663 → relanzado **PID 1356659** en `0.0.0.0:18080`. Verify prod: `/contactar/` 200 + form real, `/contacto/` 301, regresión `/`//`/podcast/` 200, `/admin` 302 (preexistente), sin errores en log.
- Sin systemd: el binario **no arranca solo tras reboot** (pendiente go-live).