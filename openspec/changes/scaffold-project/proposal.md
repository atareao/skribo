# Proposal

## Why

Skribo sustituye una instalación WordPress madura (~5.000 entradas y varios tipos de
contenido) por un CMS monousuario compilado en un único binario Rust con despliegue
inmutable en contenedor. Antes de implementar cualquier capacidad funcional (contenidos,
SEO, panel admin, MCP) hace falta un esqueleto compilable y arrancable: sin él, cada
feature posterior partiría de cero y arrastraría decisiones estructurales inconsistentes.

## What Changes

- Se crea el repositorio Rust con la estructura de módulos definida en la especificación.
- Se define el arranque del servidor HTTP con `axum`, logging estructurado y un endpoint
  de salud `GET /health`.
- Se establece la persistencia SQLite en modo WAL con pools separados de lectura y
  escritura, PRAGMAs obligatorios y migraciones embebidas (`sqlx`).
- Se crea el esquema inicial completo (`migrations/0001_init.sql`) con la tabla unificada
  `posts`, metadatos 1:1, taxonomías, comentarios, medios, redirecciones y FTS5.
- Se añade el andamiaje del frontend de administración (`admin-ui`: Vite + React 19 +
  Ant Design v6) compilando a `admin-ui/dist`.
- Se añade el `Containerfile` multi-etapa y el `Justfile` como task runner.

## Capabilities

### New Capabilities
- `http-service`: arranque del proceso `serve`, logging y endpoint de salud para
  orquestadores y comprobación de vida.
- `database`: inicialización de SQLite en WAL con pools de lectura/escritura separados,
  PRAGMAs obligatorios, migraciones embebidas y el esquema inicial del dominio.

### Modified Capabilities
<!-- Ninguna: el proyecto no tiene specs previas. -->

## Impact

- Nuevo repositorio `atareao/skribo`; sin código previo que romper.
- Dependencias nuevas (Rust): `axum`, `tokio`, `tower`, `tower-http`, `sqlx`, `clap`,
  `serde`, `tracing`, `rust-embed`. Frontend: `vite`, `react`, `antd`.
- Crea el contrato estructural (módulos, esquema de BD, esquema de build) sobre el que se
  construirán las capacidades posteriores.
- Sin impacto en sistemas externos: es un binario nuevo y aislado.
