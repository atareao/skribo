# Design

## Context

Ver `proposal.md - Why`. El proyecto parte de un repositorio vacío (solo `AGENTS.md`,
`.gitignore` y `openspec/`). No hay código previo ni specs; este change fija el contrato
estructural sobre el que se construirán todas las capacidades posteriores. La
especificación técnica completa del producto (stack, esquema, rutas, integraciones) está
descrita en el issue #1 y sirve de referencia de largo plazo.

## Goals / Non-Goals

**Goals:**
- Dejar un proyecto que compile (`cargo build --release`) y arranque (`skribo serve`)
  con HTTP y SQLite funcionando.
- Fijar la estructura de módulos, el esquema de BD y el pipeline de build (embed del
  frontend) para que las features siguientes no rediseñen la base.
- Mantener verde el gate de calidad: `clippy -D warnings`, `fmt --check`, `cargo test`.

**Non-Goals:**
- Implementar capacidades funcionales (contenidos, SSR público, SEO, panel admin, MCP,
  integraciones, migrador de WordPress). Se abordan en changes posteriores.
- Configuración dinámica en caliente (`settings` + `ArcSwap`) y Setup Wizard.
- Autenticación OIDC.

## Decisions

- **`axum` sobre `actix-web`**: se comparte el runtime `tokio` ya necesario para sqlx y
  el bus de eventos, y `tower`/`tower-http` cubren compresión, trazas y seguridad con
  middleware componible. Alternativa descartada: `actix-web` (runtime propio, sin
  ventaja clara aquí).
- **`sqlx` con SQLite embebido**: migraciones embebidas en el binario (`migrate!`) y
  consultas verificadas en compilación; coherente con el requisito de binario único.
  Alternativa descartada: `rusqlite` (más manual en async y migraciones).
- **Dos pools (`read_pool` read-only, `write_pool` con `max_connections = 1`)**: WAL
  permite lecturas concurrentes sin bloquearse con una única escritura serializada, lo
  que simplifica la corrección bajo carga y evita `SQLITE_BUSY`. El `write_pool` a 1
  conexión es la fuente de verdad para mutaciones.
- **Tipos de `post_type` con `CHECK` y slugs únicos por índice parcial**: mantiene una
  única tabla de contenidos sin tablas por tipo, respetando la especificación.
- **Frontend embebido con `rust-embed`**: el binario no depende de ficheros externos en
  runtime. Consecuencia operativa: `admin-ui/dist` debe existir antes de compilar en
  release (de ahí el orden documentado en `AGENTS.md`).
- **Esqueleto de `admin-ui` sin lógica de negocio**: solo el andamiaje Vite + React 19 +
  Ant Design v6 que compila a `dist`; las páginas se añaden en el change del panel.

## Risks / Trade-offs

- **[`rust-embed` sirve desde disco en debug, incrusta en release]** → documentado en
  `AGENTS.md`; el build de release encadena `admin-ui` antes de `cargo build --release`.
- **[`write_pool = 1` puede convertirse en cuello de botella]** → aceptable para un CMS
  monousuario; se revisará si aparece contención real.
- **[Dependencias del esquema inicial pueden evolucionar]** → el esquema inicial es la
  base; los cambios de modelo de datos se harán con migraciones nuevas, no editando
  `0001_init.sql`.
- **[Divergencia entre spec estructural y código según avance el proyecto]** →
  reconciliar `AGENTS.md` y specs al añadir cada feature.

## Migration Plan

N/A: repositorio nuevo, sin datos ni despliegue previo que migrar.

## Open Questions

<!-- Ninguna que bloquee el plan. -->
