# Spec Delta — admin_ui

## ADDED Requirements

### Requirement: Estabilidad de la suite de tests en paralelo
La suite de tests de admin-ui SHALL ejecutarse de forma determinista en modo paralelo: tres o más ejecuciones consecutivas de `npx vitest run` han de terminar con todos los tests verdes y sin excepciones no capturadas después del teardown del entorno. Los tests SHALL NOT depender de temporizadores reales (delays de user-event, animaciones de componentes) cuya duración se estire bajo contención de CPU, y la mitigación de flakiness SHALL NOT usar mecanismos de reintento.

#### Scenario: Tres ejecuciones paralelas consecutivas verdes
- **GIVEN** la suite completa de admin-ui
- **WHEN** se ejecuta `npx vitest run` tres veces consecutivas en modo paralelo
- **THEN** las tres ejecuciones terminan con 0 tests fallidos
- **AND** no hay excepciones no capturadas después del teardown del entorno

#### Scenario: Interacciones de modal bajo carga paralela
- **GIVEN** un test que abre un Modal o un Popconfirm de antd y lo confirma con user-event
- **WHEN** se ejecuta junto al resto de la suite en paralelo, con contención de CPU
- **THEN** el test termina dentro de su timeout sin depender de delays de tiempo real

#### Scenario: Mitigación sin retries
- **WHEN** se configura el runner de tests (`vite.config.ts` o `package.json`)
- **THEN** no se usa `retry`, `retryFailures` ni ningún mecanismo de reintento como solución a la flakiness

### Requirement: Tamaño de chunk del bundle de producción
El build de producción de admin-ui (`npm run build`) SHALL NOT emitir avisos de chunk superior a 500 kB. Las páginas del router SHALL cargarse de forma diferida (lazy), reutilizando el patrón existente, y el bundle SHALL mantener intactos el comportamiento Mobile-First y la navegación del panel.

#### Scenario: Build sin warning de chunk
- **GIVEN** el código de admin-ui de la feature
- **WHEN** se ejecuta `npm run build`
- **THEN** no aparece ningún aviso de chunk superior a 500 kB
- **AND** `npx tsc -b` termina con 0 errores

#### Scenario: Rutas diferidas sin romper la navegación
- **GIVEN** el router con páginas cargadas vía lazy
- **WHEN** se navega a cualquier ruta del panel
- **THEN** la página correspondiente se renderiza mostrando su fallback de carga mientras resuelve
- **AND** el comportamiento Mobile-First (Drawer <768px, Sider en escritorio) es intacto

#### Scenario: Excepción documentada
- **GIVEN** que el code-splitting no consigue bajar el chunk más grande de 500 kB
- **WHEN** se decide mantener el chunk grande
- **THEN** la excepción con su justificación queda documentada en `docs/`
