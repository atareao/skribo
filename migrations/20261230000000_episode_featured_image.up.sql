-- Imagen destacada del episodio (paridad atareao.es): URL legacy de
-- wp-content/uploads (p. ej. /wp-content/uploads/2026/12/e855_sqr-1200x1200.jpg),
-- servida por la ruta /wp-content/uploads/{*path}. Nullable: sin imagen,
-- tarjeta y detalle se renderizan sin figura. La fija el import WXR (variante
-- post-thumbnail del adjunto referenciado en _thumbnail_id) o el backfill
-- desde la BD original de WordPress.
ALTER TABLE episodes ADD COLUMN featured_image_url TEXT;