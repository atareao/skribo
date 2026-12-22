# admin-ui-flakiness-chunk (issue #91)

## Qué es

Resolución de la flakiness de los tests de `admin-ui` en modo paralelo y del
chunk >500 kB de `npm run build`. Sin retries, sin subir `testTimeout`, sin
reducir workers: corrección de causa raíz.

## Mecanismo diagnosticado

1. **nwsapi/cssinjs (~70% del CPU)**: antd inyecta sus reglas como `<style>`
   con marca `data-rc-order` (cssinjs). jsdom parsea cada regla (motor nwsapi)
   y resuelve la cascada en cada `getComputedStyle`. Perfil V8
   (`--cpu-prof`, `--pool=threads`): compile 497 ms + compileSelector 308 ms +
   has 301 ms + parse 284 ms ≈ 70% del CPU de los tests Media/Modal. Bajo
   contención paralela (inflación ×2.4) los tests más lentos superaban
   `testTimeout`.
2. **Contaminación de `message`**: el holder imperativo de antd escapa al
   `cleanup()` de RTL; un mensaje de éxito de un test se colaba en los tests
   de error 400/413 de Media.
3. **Timers de user-event**: el `delay` por defecto programa `setTimeout`
   reales por cada pointer/key event; `getClickPosition` de rc-motion añadía
   timers de 100 ms que quedaban pendientes tras el teardown (sentinel RED).
4. **Race latente en EpisodeEditor**: `getAllByText` síncrono sobre un mensaje
   de antd que renderiza fuera del `act` de RTL, enmascarado por la lentitud
   antigua de la suite.

## Solución

### `admin-ui/vitest.setup.ts`

- Se neutraliza el **contenido** de los `<style>` con marca rc parcheando el
  setter `innerHTML` (corta las dos vías de inyección: `injectCSS` y
  `updateCSS → existNode.innerHTML`, que repoblaba reglas en nodos vivos entre
  tests). La **inserción del nodo se conserva**: `syncRealContainer`
  (@rc-component/util) lee `parentNode` y hace `removeChild` sobre el
  placeholder, así que bloquear la inserción rompía el render con
  `NotFoundError`.
- Wrapper de `window.getComputedStyle`: si el elemento o algún ancestro tiene
  clase `ant-*-hidden`, devuelve un `Proxy` con `display: 'none'`. RTL
  (`isInaccessible`) recorre ancestros comprobando `display`; antd usa
  `leavedClassName` `${prefixCls}-hidden` con `display: none` en su CSS. Es el
  único efecto visible de las reglas de antd del que dependen los tests
  (verificado A/B: sin el wrapper fallan los Popconfirm de TemplateEdit y
  CssThemeEdit).
- `afterEach`: import **dinámico** de antd + `message.destroy()`. El import
  estático se hoistea por encima del cuerpo del setup y antd se evalúa antes
  de instalar la interceptación (vuelven los timers de 100 ms).
- Interceptación de `getClickPosition` de user-event (fuente contiene
  `mousePosition`).

### Tests

- `src/test-utils/user.ts`: factory `setupUser()` con `delay: null` (la usan
  los 36 ficheros de test; admite overrides puntuales como `advanceTimers`).
- `src/pages/EpisodeEditor.test.tsx`: `getAllByText` → `findAllByText` (race
  del punto 4; los otros dos tests del fichero ya usaban `findByText`).
- `src/pages/ModalInteractionLeak.test.tsx`: sentinel de regresión — 0 timers
  y 0 rAF pendientes tras confirmar/cerrar Modal/Popconfirm (+2 rAF de
  drenaje).
- `SettingsForm.test.tsx`: aserción de `ant-btn-loading` pasa a `waitFor`
  (estado intermedio asíncrono con `delay: null`).

### Chunking

- `src/router.tsx`: 6 rutas convertidas a `lazy:` (SetupWizard, Posts, PostNew,
  PostEdit, Settings, Media) siguiendo el patrón react-router ya existente.
  **El índice Dashboard se queda eager a propósito**: la inicialización del
  data router espera a `lazy()` en la coincidencia inicial y `RouterProvider`
  pinta `null` sin fallback, lo que rompía el render síncrono del spinner de
  AdminGate en la carga de `/admin`.
- `vite.config.ts`: `manualChunks` vendor-antd / vendor-react / vendor-router.

## Resultados

- Suite: 356/356 en ~16.4 s (baseline ~78 s con fallos intermitentes).
  Aceptación: 3/3 ejecuciones consecutivas de `npx vitest run` en paralelo
  100% verdes. `npx tsc -b`: 0 errores.
- Chunk principal: 1.429,94 kB → 48 kB. Vendors cacheables por separado.

## Excepción documentada: vendor-antd 1.131 kB

`npm run build` conserva el warning de chunk >500 kB, ahora solo en
`vendor-antd` (1.131 kB). No se parte más porque:

- antd v6 es monolítico; un splitting por componente fragmentaría el grafo de
  cssinjs y arriesgaría el orden de inyección de estilos (comportamiento de
  runtime) sin beneficio real en un panel autenticado (origen único, servido
  desde el binario Rust de skribo).
- El beneficio útil ya está obtenido: el chunk de la app pasó de 1.429,94 kB
  a 48 kB y los vendors quedan cacheables independientemente del código del
  panel (antd cambia poco; el código del panel, mucho).

## Ficheros implicados

`admin-ui/vitest.setup.ts`, `admin-ui/src/test-utils/user.ts`, 36 ficheros de
test (sustitución mecánica a `setupUser()`),
`admin-ui/src/pages/{ModalInteractionLeak,EpisodeEditor,SettingsForm}.test.tsx`,
`admin-ui/src/router.tsx`, `admin-ui/vite.config.ts`.

## Follow-ups

- Error de lint preexistente en `src/api/comments.test.ts` (`_args` sin usar)
  y 6 warnings `react-hooks/exhaustive-deps` preexistentes: fuera del alcance
  de este issue.
- Si antd sube a un tamaño que degrade la carga inicial del panel, reevaluar
  splitting fino por componente midiendo antes el orden de inyección cssinjs.