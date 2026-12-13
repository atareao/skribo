# Spec Delta

## ADDED Requirements

### Requirement: robots.txt editable
`GET /robots.txt` SHALL servir el contenido de `seo.robots_txt` cuando no este vacio (tras trim), asegurando newline final y `Content-Type: text/plain`. Si esta vacio, SHALL servir el defecto generado actual (`User-agent: *`, `Allow: /`, `Sitemap: <url>`).

#### Scenario: robots.txt por defecto
- **GIVEN** `seo.robots_txt` vacio
- **WHEN** se pide `GET /robots.txt`
- **THEN** el cuerpo es el defecto actual con la URL de sitemap del sitio

#### Scenario: robots.txt personalizado
- **GIVEN** `seo.robots_txt` = "User-agent: *\nDisallow: /borrador/"
- **WHEN** se pide `GET /robots.txt`
- **THEN** el cuerpo es exactamente ese contenido (con newline final)
