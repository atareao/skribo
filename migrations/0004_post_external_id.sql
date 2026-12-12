-- external_id de posts: identificador externo (p. ej. WordPress) para la
-- idempotencia del migrador. Único parcial: los NULL conviven (contenido nativo).
ALTER TABLE posts ADD COLUMN external_id TEXT;

CREATE UNIQUE INDEX idx_posts_external_id
    ON posts(external_id)
    WHERE external_id IS NOT NULL;
