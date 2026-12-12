import { useEffect, useMemo, useState } from 'react';
import {
  Alert,
  Button,
  Grid,
  Input,
  InputNumber,
  Space,
  Switch,
  Tabs,
  Tooltip,
  Typography,
} from 'antd';
import { QuestionCircleOutlined } from '@ant-design/icons';
import PageHeader from '../components/PageHeader.tsx';
import { apiGet, apiSend, ApiErrorClass } from '../api/client';
import { categoryLabel, labelFor, tooltipFor } from '../settings/catalog';
import {
  MASKED_SECRET,
  type SettingValue,
  type SettingsResponse,
  type SettingsTestResult,
} from '../types/content';

const { Text } = Typography;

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

type IntegrationFieldType = 'string' | 'number' | 'boolean';

const INTEGRATION_FIELDS: Record<string, Record<string, IntegrationFieldType>> = {
  matrix: { homeserver: 'string', room_id: 'string', access_token: 'string' },
  valet: { endpoint: 'string', api_key: 'string' },
  mastodon: {
    instance_url: 'string',
    client_id: 'string',
    client_secret: 'string',
    access_token: 'string',
  },
  opengist: { instance_url: 'string', api_token: 'string' },
  umami: { script_url: 'string', website_id: 'string' },
  mail: { api_url: 'string', api_key: 'string' },
};

function isIntegrationCategory(cat: string): boolean {
  return Object.prototype.hasOwnProperty.call(INTEGRATION_FIELDS, cat);
}

function buildTestPayload(
  cat: string,
  values: Values,
): Record<string, string | number | boolean> {
  const spec = INTEGRATION_FIELDS[cat];
  const payload: Record<string, string | number | boolean> = {};
  for (const [field, kind] of Object.entries(spec)) {
    const raw = values[`${cat}.${field}`] ?? '';
    if (kind === 'boolean') payload[field] = raw === 'true';
    else if (kind === 'number') payload[field] = raw === '' ? 0 : Number(raw);
    else payload[field] = raw;
  }
  return payload;
}

export default function Settings() {
  const screens = Grid.useBreakpoint();
  const [categories, setCategories] = useState<Record<string, SettingValue[]>>({});
  const [values, setValues] = useState<Values>({});
  const [touchedSecrets, setTouchedSecrets] = useState<Set<string>>(new Set());
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saveOk, setSaveOk] = useState(false);
  const [testing, setTesting] = useState<Record<string, boolean>>({});
  const [testResults, setTestResults] = useState<
    Record<string, { ok: boolean; message: string } | null>
  >({});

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

  const handleTest = async (cat: string) => {
    setTesting((prev) => ({ ...prev, [cat]: true }));
    setTestResults((prev) => ({ ...prev, [cat]: null }));
    try {
      // Se envían los valores ACTUALES del formulario (sin guardar).
      // Para secretos no tocados el valor en el form sigue siendo la máscara
      // (MASKED_SECRET): se envía tal cual; el backend solo valida formato/no-vacío.
      const payload = buildTestPayload(cat, values);
      const res = await apiSend<SettingsTestResult>(`/api/admin/settings/test/${cat}`, {
        method: 'POST',
        body: JSON.stringify(payload),
      });
      const message = res.ok
        ? 'Conexión correcta (validación de formato)'
        : (res.error ?? 'Prueba fallida');
      setTestResults((prev) => ({ ...prev, [cat]: { ok: res.ok, message } }));
    } catch (err) {
      let message = 'No se pudo ejecutar la prueba';
      if (err instanceof ApiErrorClass) {
        try {
          const parsed = JSON.parse(err.message) as { error?: string };
          message = parsed.error ?? err.message;
        } catch {
          message = err.message;
        }
      }
      setTestResults((prev) => ({ ...prev, [cat]: { ok: false, message } }));
    } finally {
      setTesting((prev) => ({ ...prev, [cat]: false }));
    }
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
      // Tras guardar, los secretos pasan a "no tocados" y se representan con la
      // máscara si hay valor, o vacío si se borraron. Además resincronizamos
      // categories[*].has_value/masked (antes solo se fijaban al cargar) para que
      // el placeholder no quede obsoleto (p. ej. un secreto borrado).
      setTouchedSecrets(new Set());
      setValues((prev) => {
        const next = { ...prev };
        for (const s of allSettings) {
          if (s.is_secret) {
            // Si el usuario lo dejó vacío, queda vacío; si escribió algo, ahora
            // está guardado pero no conocemos el valor real: mostramos máscara.
            const current = prev[s.key] ?? '';
            next[s.key] = current === '' ? '' : MASKED_SECRET;
          }
        }
        return next;
      });
      setCategories((prev) => {
        const next: Record<string, SettingValue[]> = {};
        for (const [cat, items] of Object.entries(prev)) {
          next[cat] = items.map((s) => {
            if (!s.is_secret) return s;
            const current = values[s.key] ?? '';
            const hasValue = current !== '';
            return {
              ...s,
              has_value: hasValue,
              masked: hasValue ? MASKED_SECRET : undefined,
            };
          });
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

  const sortedCategoryNames = useMemo(
    () =>
      [...Object.keys(categories)].sort((a, b) =>
        categoryLabel(a).localeCompare(categoryLabel(b), 'es'),
      ),
    [categories],
  );

  // antd v6: `tabPosition` está deprecado; `tabPlacement` usa propiedades
  // lógicas ('start' ≈ left en LTR) en lugar de 'left'/'right'.
  // `screens.md ?? true`: en el primer render `useBreakpoint()` aún no ha
  // resuelto ningún matchMedia (screens === {}); asumir escritorio evita el
  // flicker de pestañas horizontales antes de pasar a verticales.
  const tabPlacement = (screens.md ?? true) ? 'start' : 'top';

  return (
    <div>
      <Space orientation="vertical" size="middle" style={{ width: '100%' }}>
        <PageHeader
          title="Configuración"
          description="Ajustes del sitio agrupados por categoría. Los secretos se muestran enmascarados."
          extra={
            <Button type="primary" onClick={handleSave} loading={saving} disabled={loading || saving}>
              Guardar
            </Button>
          }
        />

        {loadError && <Alert type="error" title={loadError} showIcon />}
        {saveError && <Alert type="error" title={saveError} showIcon />}
        {saveOk && <Alert type="success" title="Ajustes guardados" showIcon />}

        {sortedCategoryNames.length > 0 ? (
          <Tabs
            tabPlacement={tabPlacement}
            items={sortedCategoryNames.map((cat) => {
              const fields = [...(categories[cat] ?? [])].sort((a, b) =>
                labelFor(a.key).localeCompare(labelFor(b.key), 'es'),
              );
              return {
                key: cat,
                label: categoryLabel(cat),
                children: (
                  <Space orientation="vertical" size="small" style={{ width: '100%' }}>
                    {fields.map((s) => {
                      const value = values[s.key] ?? '';
                      const label = labelFor(s.key);
                      const tooltip = tooltipFor(s.key);
                      return (
                        <div key={s.key} style={{ maxWidth: 720 }}>
                          <label
                            htmlFor={s.key}
                            style={{ display: 'block', fontWeight: 500, marginBottom: 4 }}
                          >
                            <span>{label}</span>
                            {tooltip && (
                              // trigger con 'focus' + tabIndex: el icono es
                              // alcanzable por teclado y el tooltip aparece
                              // al recibir el foco (no solo al pasar el ratón).
                              <Tooltip title={tooltip} trigger={['hover', 'focus']}>
                                <QuestionCircleOutlined
                                  role="img"
                                  tabIndex={0}
                                  aria-label={`Ayuda sobre ${label}`}
                                  style={{ marginLeft: 6, color: 'rgba(0, 0, 0, 0.45)', cursor: 'help' }}
                                />
                              </Tooltip>
                            )}
                          </label>
                          {s.is_secret ? (
                            <Input.Password
                              id={s.key}
                              value={value}
                              onChange={(e) => touchSecret(s.key, e.target.value)}
                              placeholder={s.has_value ? MASKED_SECRET : 'Sin valor'}
                              autoComplete="off"
                            />
                          ) : isBooleanSetting(s) ? (
                            <div>
                              <Switch
                                id={s.key}
                                checked={value === 'true'}
                                onChange={(checked) =>
                                  setValue(s.key, checked ? 'true' : 'false')
                                }
                              />
                            </div>
                          ) : isNumericSetting(s) ? (
                            <InputNumber
                              id={s.key}
                              style={{ width: '100%' }}
                              value={value === '' ? null : Number(value)}
                              onChange={(n) =>
                                setValue(s.key, n === null ? '' : String(n))
                              }
                            />
                          ) : (
                            <Input
                              id={s.key}
                              value={value}
                              onChange={(e) => setValue(s.key, e.target.value)}
                            />
                          )}
                        </div>
                      );
                    })}
                    {isIntegrationCategory(cat) && (
                      <div style={{ marginTop: 8 }}>
                        <Space orientation="vertical" size="small" style={{ width: '100%' }}>
                          <Button
                            onClick={() => void handleTest(cat)}
                            loading={!!testing[cat]}
                            disabled={loading}
                          >
                            {`Probar ${cat}`}
                          </Button>
                          {testResults[cat] && (
                            <Alert
                              type={testResults[cat]?.ok ? 'success' : 'error'}
                              title={testResults[cat]?.message}
                              showIcon
                            />
                          )}
                        </Space>
                      </div>
                    )}
                  </Space>
                ),
              };
            })}
          />
        ) : (
          !loading && !loadError && <Text type="secondary">No hay ajustes disponibles.</Text>
        )}
      </Space>
    </div>
  );
}
