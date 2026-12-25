# PLAN-040 — Importación completa de atareao.es (WXR completo: CPTs + comentarios)

- **Issue:** #114
- **Rama:** `feature/import-wxr-completo` (desde `development`)
- **Fecha:** 2026-12-25

## Objetivo

Completar la migración Model B de atareao.es: importar en skribo TODO el contenido
restante del WordPress (CPTs `podcast`, `software`, `aplicacion`, `tutorial`, `capitulo`
+ páginas + comentarios), preservando URLs y SEO y sin duplicar los 859 episodios de
podcast ya importados.

## Fuente de datos

- BD WordPress (solo lectura): `/data/containers/volumes/wprs-database/_data/site.sqlite`
- Contenedor: `wprs` (localhost:8081), comando base de export:
  `podman exec wprs /usr/local/bin/wprs wp --config=/tmp/wprs.toml --path=/srv/wprs export --stdout > /tmp/skribo-export-base.xml`
- Conteos de la BD: post 976, page 20 (+1 draft), podcast 857, software 858 (+1 draft),
  aplicacion 79, tutorial 38, capitulo 380 (+4 draft), attachment 4606;
  `wp_comments`: 10098 approved + 11 post-trashed.
- Rewrite rules: `podcast/<slug>/`, `software/<slug>/`, `aplicacion/<slug>/`,
  `tutorial/<slug>/`, y capítulos `tutorial/<tutorial_slug>/<capitulo_slug>/`.

## Fases y tareas

### Fase 0 — Export WXR completo (script ad-hoc, fuera del repo)

- [ ] Script `/tmp/opencode/export_all_wxr.py`: parte del export base de wprs, añade
      los `<item>` de los CPTs con sus `postmeta` (JSON → PHP serialize) y todos los
      `<wp:comment>` + `<wp:commentmeta>`; reescribe `http://localhost:8081` →
      `https://atareao.es`.
- [ ] Resolver el tutoríal padre de los `capitulo` (en la BD tienen `post_parent=0`).
- [ ] Validar con `xmllint --noout`; contar ítems por `wp:post_type` y comentarios.
- [ ] Salida en `/tmp/opencode/skribo-export-complete.xml`.

### Fase 1 — SDD (OpenSpec)

- [ ] `openspec new change import-wxr-comments-cpts` con:
      - Contratos: extensión de `WxrItem` con comentarios, cambios en `series_for_item`
        (`aplicacion` → serie «aplicaciones», `capitulo` → capítulo del tutorial padre),
        persistencia en `comments` y en `episodes`.
      - Escenarios BDD: import de CPTs, import de comentarios (approved/pending/spam,
        jerarquía `parent_id`), idempotencia por slug reejecutando el import.
- [ ] **Parar y esperar aprobación del usuario.**

### Fase 2 — TDD (Red-Green-Refactor)

- [ ] Tests de parseo de `<wp:comment>` en `src/import/wxr.rs`.
- [ ] Tests de mapeo `aplicacion` / `capitulo` en `series_for_item`.
- [ ] Tests de persistencia de comentarios e idempotencia del import.
- [ ] `cargo test --all-features` · `cargo clippy --all-features -- -D warnings` · `cargo fmt --check`.

### Fase 3 — Import real

- [ ] Backup: `cp /data/skribo.db /tmp/opencode/skribo.db.bak`.
- [ ] Ejecutar el import con el WXR completo sobre `/data/skribo.db`.
- [ ] Verificar que NO se duplican los 859 podcast ya importados ni los comentarios.
- [ ] Comprobar rutas públicas y SEO (invariante del repo).

### Fase 4 — Cierre

- [ ] `docs/importacion-atareao.md`.
- [ ] PR a `development`, commits con gitmoji, archivar plan como
      `plans/PLAN-040-ARCHIVED.md`.

## Riesgos

- `skribo` hoy NO parsea `<wp:comment>`: feature nueva obligada.
- `capitulo` sin `post_parent`: hay que derivar el tutorial por rewrite rules o taxonomía.
- Los `<link>` del export de wprs apuntan a `http://localhost:8081` (home local).
- Idempotencia del import por slug: no romper los 859 podcast existentes.