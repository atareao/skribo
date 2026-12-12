import { useEffect, useMemo, useState } from 'react';
import {
  Alert,
  Button,
  Collapse,
  Input,
  InputNumber,
  Space,
  Switch,
  Typography,
} from 'antd';
import { apiGet, apiSend, ApiErrorClass } from '../api/client';
import {
  MASKED_SECRET,
  type SettingValue,
  type SettingsResponse,
} from '../types/content';

const { Text, Title, Paragraph } = Typography;

type Values = Record<string, string>;

function isBooleanSetting(s: SettingValue): boolean {
  return s.value === 'true' || s.value === 'false';
}

function isNumericSetting(s: SettingValue): boolean {
  // Heurística conservadora: claves numéricas conocidas o sufijos comunes.
  return (
    s.key.endsWith('.port') ||
    s.key.endsWith('.posts_per_page') ||
    s.key.endsWith('_port') ||
    s.key.endsWith('_per_page')
  );
}

function initialValue(s: SettingValue): string {
  if (s.is_secret) {
    if (s.has_value) return s.masked ?? MASKED_SECRET;
    return '';
  }
  return s.value ?? '';
}

function buildPayload(
  settings: SettingValue[],
  values: Values,
  touchedSecrets: ReadonlySet<string>,
): Record<string, string> {
  const payload: Record<string, string> = {};
  for (const s of settings) {
    if (s.is_secret) {
      payload[s.key] = touchedSecrets.has(s.key) ? (values[s.key] ?? '') : MASKED_SECRET;
    } else {
      payload[s.key] = values[s.key] ?? '';
    }
  }
  return payload;
}

function flatten(categories: Record<string, SettingValue[]>): SettingValue[] {
  return Object.values(categories).flat();
}

export default function Settings() {
  const [categories, setCategories] = useState<Record<string, SettingValue[]>>({});
  const [values, setValues] = useState<Values>({});
  const [touchedSecrets, setTouchedSecrets] = useState<Set<string>>(new Set());
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saveOk, setSaveOk] = useState(false);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      setLoading(true);
      setLoadError(null);
      try {
        const data = await apiGet<SettingsResponse>('/api/admin/settings');
        if (cancelled) return;
        const cats = data.categories ?? {};
        setCategories(cats);
        const next: Values = {};
        for (const s of flatten(cats)) {
          next[s.key] = initialValue(s);
        }
        setValues(next);
        setTouchedSecrets(new Set());
      } catch (err) {
        if (cancelled) return;
        const msg =
          err instanceof ApiErrorClass
            ? err.message
            : 'No se pudieron cargar los ajustes';
        setLoadError(msg);
      } finally {
        if (!cancelled) setLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const allSettings = useMemo(() => flatten(categories), [categories]);

  const setValue = (key: string, val: string) => {
    setValues((prev) => ({ ...prev, [key]: val }));
  };

  const touchSecret = (key: string, val: string) => {
    setTouchedSecrets((prev) => {
      const next = new Set(prev);
      next.add(key);
      return next;
    });
    setValue(key, val);
  };

  const handleSave = async () => {
    setSaving(true);
    setSaveError(null);
    setSaveOk(false);
    try {
      const payload = buildPayload(allSettings, values, touchedSecrets);
      await apiSend<unknown>('/api/admin/settings', {
        method: 'PUT',
        body: JSON.stringify(payload),
      });
      setSaveOk(true);
      // Tras guardar, los secretos modificados pasan a considerarse "no tocados"
      // pero mantenemos la máscara como representación si había valor.
      setTouchedSecrets(new Set());
      setValues((prev) => {
        const next = { ...prev };
        for (const s of allSettings) {
          if (s.is_secret) {
            // Si el usuario lo dejó vacío, queda vacío; si escribió algo, ahora
            // está guardado pero no conocemos la máscara real del server: mostramos máscara.
            const current = prev[s.key] ?? '';
            next[s.key] = current === '' ? '' : MASKED_SECRET;
          }
        }
        return next;
      });
    } catch (err) {
      let msg = 'No se pudieron guardar los ajustes';
      if (err instanceof ApiErrorClass) {
        // El backend responde {"error":"..."} como texto JSON en 400.
        try {
          const parsed = JSON.parse(err.message) as { error?: string };
          msg = parsed.error ?? err.message;
        } catch {
          msg = err.message;
        }
      }
      setSaveError(msg);
    } finally {
      setSaving(false);
    }
  };

  const categoryNames = Object.keys(categories);

  return (
    <div>
      <Space orientation="vertical" size="middle" style={{ width: '100%' }}>
        <div>
          <Title level={2} style={{ marginBottom: 0 }}>
            Configuración
          </Title>
          <Paragraph type="secondary" style={{ marginBottom: 0 }}>
            Ajustes del sitio agrupados por categoría. Los secretos se muestran enmascarados.
          </Paragraph>
        </div>

        {loadError && <Alert type="error" title={loadError} showIcon />}
        {saveError && <Alert type="error" title={saveError} showIcon />}
        {saveOk && <Alert type="success" title="Ajustes guardados" showIcon />}

        {categoryNames.length > 0 ? (
          <Collapse
            defaultActiveKey={categoryNames}
            items={categoryNames.map((cat) => ({
              key: cat,
              label: cat,
              children: (
                <Space orientation="vertical" size="small" style={{ width: '100%' }}>
                  {(categories[cat] ?? []).map((s) => {
                    const value = values[s.key] ?? '';
                    return (
                      <div key={s.key} style={{ maxWidth: 720 }}>
                        <label
                          htmlFor={s.key}
                          style={{ display: 'block', fontWeight: 500, marginBottom: 4 }}
                        >
                          {s.key}
                        </label>
                        {s.description && (
                          <Text
                            type="secondary"
                            style={{ display: 'block', marginBottom: 4, fontSize: 12 }}
                          >
                            {s.description}
                          </Text>
                        )}
                        {s.is_secret ? (
                          <Input.Password
                            id={s.key}
                            aria-label={s.key}
                            value={value}
                            onChange={(e) => touchSecret(s.key, e.target.value)}
                            placeholder={s.has_value ? MASKED_SECRET : 'Sin valor'}
                            autoComplete="off"
                          />
                        ) : isBooleanSetting(s) ? (
                          <div>
                            <Switch
                              id={s.key}
                              aria-label={s.key}
                              checked={value === 'true'}
                              onChange={(checked) =>
                                setValue(s.key, checked ? 'true' : 'false')
                              }
                            />
                          </div>
                        ) : isNumericSetting(s) ? (
                          <InputNumber
                            id={s.key}
                            aria-label={s.key}
                            style={{ width: '100%' }}
                            value={value === '' ? null : Number(value)}
                            onChange={(n) =>
                              setValue(s.key, n === null ? '' : String(n))
                            }
                          />
                        ) : (
                          <Input
                            id={s.key}
                            aria-label={s.key}
                            value={value}
                            onChange={(e) => setValue(s.key, e.target.value)}
                          />
                        )}
                      </div>
                    );
                  })}
                </Space>
              ),
            }))}
          />
        ) : (
          !loading && !loadError && <Text type="secondary">No hay ajustes disponibles.</Text>
        )}

        <div>
          <Button type="primary" onClick={handleSave} loading={saving} disabled={loading}>
            Guardar
          </Button>
        </div>
      </Space>
    </div>
  );
}
