# Markdown Pipeline (markdown-pipeline)

**Qué es:** Pipeline de precompilación de Markdown a HTML (`content_html`) para optimizar el rendimiento de lectura, evitando renderizado en cada request.
**Ficheros implicados:** `src/markdown.rs`, `src/content/models.rs`.
**Cómo funciona:**
1. **Pipeline:** Comrak (GFM) + Syntect (sintaxis) + Ammonia (saneado anti-XSS).
2. **Orden seguro:** Renderizado → Sanitización → Expansión Gist → TOC.
3. **Expansión Gist:** `{{gist:ID}}` se expande solo en nodos de texto fuera de bloques de código (`code`/`pre`) o atributos. ID inválido se mantiene como literal.
4. **TOC:** Generación de Tabla de Contenidos con anclas.
5. **Precompilación:** `content_html` se genera al guardar.
6. **CLI:** `skribo reindex` recompila HTML y reconstruye `posts_fts`.
**Variables/Config:** Ninguna configuración específica; depende de las librerías (comrak, syntect, ammonia).
**Cómo habilitar/desplegar:** Ejecutar `skribo reindex` después de cualquier cambio en el contenido.
**Decisiones:** Precompilar HTML para reducir latencia de lectura. Sanitizar con Ammonia para seguridad (anti-XSS).
**Follow-ups:** Investigar y resolver el residual conocido de embed `<div>` en contexto inline.