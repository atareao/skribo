-- Contador de views con dedup por IP/día (paridad atareao.es: atareao-views).
-- episodes.views: contador denormalizado (lectura O(1) en el detalle).
-- episode_view_log: dedup — una fila por (episodio, ip_hash, día UTC);
-- el contador sólo se incrementa cuando la fila es nueva (UNIQUE).
ALTER TABLE episodes ADD COLUMN views INTEGER NOT NULL DEFAULT 0;

CREATE TABLE episode_view_log (
    episode_id INTEGER NOT NULL,
    ip_hash    TEXT    NOT NULL,
    day        TEXT    NOT NULL,
    UNIQUE (episode_id, ip_hash, day)
);

CREATE INDEX idx_episode_view_log_episode ON episode_view_log(episode_id);