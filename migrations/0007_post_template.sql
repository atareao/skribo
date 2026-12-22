-- Migración 0007: plantilla opcional por post (NULL = por defecto del tipo)
ALTER TABLE posts ADD COLUMN template_name TEXT;
