# Tasks

## 1. Andamiaje del repositorio

- [ ] 1.1 Crear `Cargo.toml` con las dependencias base (`axum`, `tokio`, `tower`, `tower-http`, `sqlx`, `clap`, `serde`, `serde_json`, `tracing`, `tracing-subscriber`, `rust-embed`) y verificar con `cargo build` que compila
- [ ] 1.2 Crear la estructura de `src/` según la especificación (`main.rs`, `config.rs`, `error.rs`, `db/`, `markdown/`, `integrations/`, `notifications/`, `mcp/`, `web/`, `api/`, `migrate/`) con módulos vacíos conectados desde `main.rs`, y verificar que `cargo build` sigue en verde
- [ ] 1.3 Crear `Justfile` con recetas `build`, `dev`, `test`, `lint`, `fmt`, `ui` y verificar con `just --list` que las recetas aparecen
- [ ] 1.4 Crear el esqueleto `admin-ui/` (Vite + React 19 + TypeScript + Ant Design v6) con `package.json` y `vite.config.ts` y verificar con `npm ci && npm run build` que genera `admin-ui/dist`
- [ ] 1.5 Crear `Containerfile` multi-etapa (ui-builder → rust-builder → distroless) y verificar con `docker build` / `podman build` que la imagen se construye (o documentar el bloqueo si no hay runtime disponible)

## 2. Persistencia SQLite (database)

- [ ] 2.1 Escribir `migrations/0001_init.sql` con el esquema completo (tablas del dominio + `posts_fts` + índices) y verificar aplicándolo sobre una BD temporal con `sqlite3` que crea todas las tablas y rechaza un `post_type` inválido
- [ ] 2.2 Escribir los tests de escenario del capability `database` en `src/db/mod.rs` (`#[cfg(test)]`): WAL/PRAGMAs, pool de lectura read-only, pool de escritura, migración de BD vacía y de BD ya migrada; ejecutar `cargo test db` y confirmar que fallan en RED
- [ ] 2.3 Implementar en `src/db/mod.rs` la apertura de SQLite con los PRAGMAs obligatorios y los pools `read_pool` (read-only) y `write_pool` (máx. 1), y verificar con `cargo test db` en GREEN
- [ ] 2.4 Integrar las migraciones embebidas con `sqlx::migrate!` aplicadas al arrancar de forma idempotente y verificar con los tests de 2.2 en GREEN
- [ ] 2.5 Documentar la capa de datos en `docs/database.md` (PRAGMAs, pools, migraciones, esquema inicial) y verificar que las rutas/comandos citados existen

## 3. Servicio HTTP (http-service)

- [ ] 3.1 Escribir los tests de escenario del capability `http-service` (endpoint `/health`, enlace por defecto y personalizado, log de arranque, apagado ordenado) y ejecutar `cargo test http` para confirmar el estado RED
- [ ] 3.2 Implementar en `src/web/mod.rs` el router `axum` con `GET /health` devolviendo `200` y `{"status":"ok"}` y verificar con `cargo test http` en GREEN
- [ ] 3.3 Implementar en `src/main.rs` el subcomando `serve` (`clap`) que lee host/puerto de la configuración de arranque y enlaza el listener, y verificar con `cargo run -- serve` que escucha y responde a `/health`
- [ ] 3.4 Implementar el logging estructurado (`tracing`/`tracing-subscriber`) con nivel configurable y verificar que el arranque emite el registro de la dirección de escucha
- [ ] 3.5 Implementar el apagado ordenado ante `SIGTERM` y verificar que el proceso libera el puerto al terminar
- [ ] 3.6 Documentar el arranque del servicio en `docs/http-service.md` (subcomando, `/health`, variables de arranque) y verificar que los comandos citados se ejecutan tal cual

## 4. Verificación de integración

- [ ] 4.1 Ejecutar `cargo clippy -- -D warnings` y `cargo fmt --check` y confirmar salida limpia
- [ ] 4.2 Ejecutar la suite completa `cargo test` y confirmar que todos los escenarios de `http-service` y `database` pasan
- [ ] 4.3 Verificar end-to-end: `cargo run -- serve` sobre una BD nueva aplica migraciones al arrancar y `GET /health` responde `200`
