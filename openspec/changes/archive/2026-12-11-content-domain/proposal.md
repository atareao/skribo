# Proposal: Dominio de Contenidos, Markdown Pipeline y FTS5
## Motivación
El sistema actual carece de un dominio de contenidos estructurado (`posts`), un pipeline robusto para la conversión de Markdown a HTML listo para SSR/visualización, y capacidades de búsqueda avanzada. Esto limita la funcionalidad de la aplicación, especialmente en la gestión de contenido y la experiencia de usuario.

## Capacidades Nuevas
1. **`content-posts`**: Definición completa del modelo de contenido (tipos, slugs, metadatos, taxonomías) y API admin CRUD.
2. **`markdown-pipeline`**: Precompilación de `content_html` al guardar usando comrak + syntect + ammonia, garantizando seguridad (anti-XSS) y riqueza (TOC, Gist).
3. **`full-text-search`**: Implementación de FTS5 sincronizado con el modelo de posts, permitiendo búsquedas relevantes e insensibles a diacríticos.

## Impacto
*   **Positivo**: Estructura de datos clara, contenido seguro y optimizado para visualización, búsqueda avanzada.
*   **Negativo**: Aumento de complejidad en la capa de persistencia (triggers/mantenimiento de FTS5) y en el pipeline de guardado (precompilación de MD).

## No-Goals
- Implementación de SSR público o SEO.
- Desarrollo de comentarios, integraciones (Matrix, Mastodon, OpenGist, Umami).
- Modificaciones en la capa de autenticación (OIDC, Setup Wizard).
- Implementación de CLI `migrate`/`check`/`backup` (solo `reindex` como parte del pipeline de contenido).