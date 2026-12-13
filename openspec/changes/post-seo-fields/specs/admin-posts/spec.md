# Spec Delta

## ADDED Requirements

### Requirement: Sección SEO en el editor de posts
El editor de posts SHALL incluir una sección **SEO** con: meta título (con contador), meta descripción (con contador), URL canónica (opcional), OpenGraph (título, descripción, imagen vía selector de medios), interruptor `noindex` y palabra clave objetivo. Los campos SHALL ser opcionales, SHALL cargarse al editar y SHALL enviarse en el payload de crear/actualizar. Los contadores SHALL mostrar el número de caracteres respecto a una guía (p. ej. 60/160).

#### Scenario: Edición y guardado de SEO
- **GIVEN** un post abierto en el editor
- **WHEN** el usuario rellena meta título/descripción y guarda
- **THEN** el payload incluye esos campos y se persisten

#### Scenario: Precarga de SEO en edición
- **GIVEN** un post existente con campos SEO
- **WHEN** se abre en el editor
- **THEN** los campos SEO aparecen precargados

#### Scenario: Contador de caracteres
- **GIVEN** el campo meta título
- **WHEN** el usuario escribe
- **THEN** se muestra el número de caracteres frente a la guía recomendada

#### Scenario: Selección de imagen OG
- **GIVEN** la sección SEO
- **WHEN** el usuario elige una imagen vía el selector de medios
- **THEN** `og_image_id` queda fijado (con vista previa) y se envía al guardar
