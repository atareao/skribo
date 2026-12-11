# Content Posts (content-posts)

**Qué es:** El dominio de contenidos gestiona los posts del sistema, definidos por un discriminador `post_type` con 7 tipos distintos.
**Ficheros implicados:** `src/content/{models,db,mod}.rs`, `src/api/posts.rs`.
**Cómo funciona:**
- CRUD administrado vía API: `GET/POST/PUT/DELETE /api/admin/posts`.
- Identificación única: UUID v7 y slugs únicos por `post_type` (409 en caso de colisión).
- Restricciones de integridad: FKs (`ON DELETE SET NULL`) y validación de capítulos (400).
- API soporta filtros y paginación.
**Variables/Config:** Configuración de la base de datos (`DB_PATH`) y permisos de admin (`SKRIBO_...`).
**Cómo habilitar/desplegar:** Asegurar que la configuración de la DB y los permisos de admin estén definidos en las variables de entorno `SKRIBO_*`.
**Decisiones:** Uso de UUID v7 para garantizar unicidad temporal y slugs únicos por tipo para evitar colisiones entre diferentes `post_type`.
**Follow-ups:** Implementar endpoints para `/terms` y asegurar que todos los metadatos necesarios estén incluidos en el payload de la API.