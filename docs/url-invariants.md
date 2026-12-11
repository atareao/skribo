# Invariantes de URL (url-invariants)

**Qué es:** Las reglas que mantienen estables las URLs públicas heredadas de WordPress: toda ruta pública termina en `/`, las URLs viejas redirigen según la tabla `redirects` antes de responder 404, y ningún destino de redirect puede salir del propio sitio.

**Ficheros implicados:** `src/public/redirects.rs` (middleware de barra final, lookup y validación same-site), `src/public/handlers.rs` (fallback público), `src/content/db.rs` (`normalize_and_validate_slug`), tabla `redirects` (`id`, `from_path`, `to_path`, `status_code`).

**Cómo funciona:**
- **Middleware 301 de barra final** (`trailing_slash_middleware`, solo sobre el router público): si la ruta no termina en `/`, responde `301` a la versión con barra **preservando la query string**. Exenciones (`is_exempt`): prefijos `/api` y `/admin`, `/health`, y cualquier ruta cuyo último segmento contenga `.` (ficheros, `/feed.xml`, `/sitemap.xml`… nunca llevan barra).
- **Lookup `redirects` antes del 404** (`public_fallback`): si ninguna ruta casa, se busca `from_path` tal cual y en su forma con/sin barra final; si hay fila, se responde con el `status_code` guardado (301/302/307/308; desconocido → 301). Sin fila, 404 renderizada.
- **Same-site only** (`is_safe_redirect_target`): el destino debe empezar por `/` y NO por `//` (nada de protocol-relative a `evil.com`). Se rechaza además cualquier destino con CR/LF — literales o percent-encoded (`%0d`/`%0a`) — y separadores en la **posición de autoridad** aunque vengan encoded: tras decodificar percent repetidamente (hasta 3 pasadas: `/%2f%2fevil.com`, `/%5cevil.com`, `%2f%2f…`, `/%252f…`) el destino no puede empezar por `//` ni `/\`. Un destino inválido cae a 404 (no es error del servidor ni redirect). Los **self-loops** (origen y destino normalizan al mismo path) también responden 404. Los redirects legítimos same-site conservan intactos `to_path` y `status_code`.
- **Slug canónico**: la validación acepta solo `^[a-z0-9]+(?:-[a-z0-9]+)*$` (sin barras, espacios, `..` ni guiones iniciales/finales/dobles) y la normalización en create/update aplica **trim + minúsculas** antes de validar (`normalize_and_validate_slug`). Es decir: el slug se canonicaliza al guardar — `Hola-Mundo ` se almacena como `hola-mundo` y cualquier otra cosa es un 400 de validación.

**Variables/Config:** Ninguna por entorno: las redirections viven en la tabla `redirects` (gestionable por SQL/API según fase) y las invariantes son comportamiento del binario.

**Cómo habilitar/desplegar:** Automático al servir. Para dar de alta un redirect heredado: insertar la fila (`from_path` con barra final, `to_path` mismo sitio, `status_code` deseado) y pedir la URL vieja.

**Decisiones:**
- Destino inválido ⇒ 404 renderizada, no 500: un redirect peligroso en BD degrada a «no encontrado» en vez de a open-redirect o bucle.
- La decodificación percent repetida (acotada a 3 pasadas) cubre el doble-encoded sin coste: solo se inspecciona el prefijo de autoridad, así que un `%2f` legítimo en mitad del path no se bloquea.
- Canonicalizar el slug al escribir (trim+minúsculas) en vez de rechazar: las URLs públicas son minúsculas por construcción y el middleware de barra solo tiene que añadir `/`.

**Follow-ups:** UI de gestión de `redirects` en el panel admin (fase de panel completo); hoy las filas se crean por migración/SQL.
