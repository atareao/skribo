import { useMemo, useState } from 'react';
import { Alert, Input, Space, Tag, Typography } from 'antd';
import { PlusOutlined } from '@ant-design/icons';

const { Text } = Typography;

/**
 * Tokens de patrón soportados por el backend (src/content/redirect_repo.rs).
 * - {number}: número de episodio (dígitos)
 * - {slug}: slug del episodio
 * - {season}: número de temporada
 * - {series_slug}: slug de la serie
 *
 * El matching/resolución la hace `redirect_repo::resolve_redirect_with_db`.
 */
export const REDIRECT_PATTERN_TOKENS = [
  { token: '{number}', label: 'Número', example: '42' },
  { token: '{slug}', label: 'Slug', example: 'episodio-42-docker' },
  { token: '{season}', label: 'Temporada', example: '1' },
  { token: '{series_slug}', label: 'Slug de serie', example: 'atareao' },
] as const;

export type RedirectPatternToken = (typeof REDIRECT_PATTERN_TOKENS)[number]['token'];

export interface RedirectPatternBuilderProps {
  /** Patrón actual (p. ej. `episodio/{number}` o `/podcast/{series_slug}/episodio/{number}/`). */
  value: string;
  /** Se emite con el patrón actualizado. */
  onChange: (pattern: string) => void;
  /** Prefijo opcional para la previsualización de coincidencia (p. ej. `/podcast/atareao/`). */
  matchPrefix?: string;
  /** Destino de ejemplo para la previsualización (p. ej. `/blog/{slug}/`). */
  sampleToPath?: string;
}

function resolveTokens(
  template: string,
  samples: Record<string, string>,
): { resolved: string; unresolved: string[] } {
  let resolved = template;
  const unresolved: string[] = [];
  for (const { token } of REDIRECT_PATTERN_TOKENS) {
    if (resolved.includes(token)) {
      const sample = samples[token];
      if (sample) {
        resolved = resolved.split(token).join(sample);
      } else {
        unresolved.push(token);
      }
    }
  }
  return { resolved, unresolved };
}

/**
 * Helper visual para construir patrones de redirección (`from_path`/`pattern`).
 *
 * - Chips de tokens soportados por el backend ({number}, {slug}, {season}, {series_slug}).
 * - Input para editar el patrón completo.
 * - Previsualización en vivo: patrón resultante + ejemplo resuelto con valores de muestra
 *   editables (el usuario puede escribir "42" para ver la resolución).
 *
 * Nota: la resolución real (p. ej. número→slug) la hace el backend con acceso a BD;
 * aquí solo se sustituyen tokens por valores de muestra.
 */
export default function RedirectPatternBuilder({
  value,
  onChange,
  matchPrefix = '',
  sampleToPath,
}: RedirectPatternBuilderProps) {
  const [samples, setSamples] = useState<Record<string, string>>({
    '{number}': '42',
    '{slug}': 'episodio-42-docker',
    '{season}': '1',
    '{series_slug}': 'atareao',
  });

  const insertToken = (token: string) => {
    if (value.includes(token)) return;
    const next = value ? `${value}${token}` : token;
    onChange(next);
  };

  const preview = useMemo(() => resolveTokens(value, samples), [value, samples]);
  const toPreview = useMemo(
    () => (sampleToPath ? resolveTokens(sampleToPath, samples) : null),
    [sampleToPath, samples],
  );

  const matchPath = useMemo(() => {
    const raw = value.trim();
    if (!raw) return '';
    // Si el patrón es relativo (sin / inicial), lo mostramos tras el prefijo.
    if (raw.startsWith('/')) return preview.resolved;
    return `${matchPrefix}${preview.resolved}`;
  }, [value, preview.resolved, matchPrefix]);

  return (
    <Space
      direction="vertical"
      size="middle"
      style={{ display: 'flex', width: '100%', minWidth: 0, overflowWrap: 'anywhere' }}
    >
      <div>
        <Text strong style={{ display: 'block', marginBottom: 8 }}>
          Tokens disponibles
        </Text>
        <Space wrap size={[4, 8]}>
          {REDIRECT_PATTERN_TOKENS.map(({ token, label }) => (
            <Tag
              key={token}
              color={value.includes(token) ? 'blue' : 'default'}
              style={{ cursor: 'pointer', userSelect: 'none' }}
              onClick={() => insertToken(token)}
              aria-label={`Insertar token ${token}`}
            >
              <PlusOutlined style={{ marginRight: 4 }} />
              {label} <Text type="secondary">{token}</Text>
            </Tag>
          ))}
        </Space>
        <Text type="secondary" style={{ display: 'block', marginTop: 6, fontSize: 12 }}>
          Pulsa un token para insertarlo en el patrón. Soportados por el backend: {'{number}'}, {'{slug}'}, {'{season}'}, {'{series_slug}'}.
        </Text>
      </div>

      <div>
        <Text strong style={{ display: 'block', marginBottom: 4 }}>
          Patrón (from_path / pattern)
        </Text>
        <Input
          aria-label="Patrón de redirección"
          placeholder="episodio/{number}"
          value={value}
          onChange={(e) => onChange(e.target.value)}
          allowClear
        />
      </div>

      <div>
        <Text strong style={{ display: 'block', marginBottom: 8 }}>
          Valores de ejemplo (previsualización)
        </Text>
        <Space wrap size="middle">
          {REDIRECT_PATTERN_TOKENS.map(({ token, label }) => (
            <div key={token} style={{ minWidth: 160 }}>
              <Text type="secondary" style={{ display: 'block', fontSize: 12 }}>
                {label} ({token})
              </Text>
              <Input
                size="small"
                aria-label={`Valor de ejemplo para ${label}`}
                value={samples[token] ?? ''}
                onChange={(e) =>
                  setSamples((prev) => ({ ...prev, [token]: e.target.value }))
                }
                placeholder={token}
              />
            </div>
          ))}
        </Space>
      </div>

      <div>
        <Text strong style={{ display: 'block', marginBottom: 4 }}>
          Previsualización en vivo
        </Text>
        <Space direction="vertical" size={4} style={{ display: 'flex' }}>
          <Text>
            <Text type="secondary">Patrón resultante: </Text>
            <Text code>{value || '(vacío)'}</Text>
          </Text>
          <Text>
            <Text type="secondary">Ejemplo resuelto: </Text>
            <Text code>{preview.resolved || '(vacío)'}</Text>
          </Text>
          {matchPath ? (
            <Text>
              <Text type="secondary">Coincide (ejemplo): </Text>
              <Text code>{matchPath}</Text>
              {toPreview ? (
                <>
                  <Text type="secondary"> → Redirige a: </Text>
                  <Text code>{toPreview.resolved}</Text>
                </>
              ) : null}
            </Text>
          ) : null}
          {preview.unresolved.length > 0 ? (
            <Alert
              type="info"
              showIcon
              message={`Tokens sin valor de ejemplo: ${preview.unresolved.join(', ')}`}
            />
          ) : null}
        </Space>
      </div>
    </Space>
  );
}
