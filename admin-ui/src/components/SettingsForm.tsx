import { useEffect, useMemo, useState } from 'react';
import {
  Alert,
  Button,
  Grid,
  Input,
  InputNumber,
  Skeleton,
  Space,
  Switch,
  Tabs,
  Tag,
  Typography,
} from 'antd';
import PageHeader from './PageHeader.tsx';
import FormField from './FormField.tsx';
import { useSettings, useTestSettings, useUpdateSettings } from '../hooks/useSettings.ts';
import { categoryLabel, labelFor, tooltipFor } from '../settings/catalog.ts';
import {
  buildSettingsPayload,
  buildTestPayload,
  flattenSettings,
  initialSettingsValues,
  isIntegrationCategory,
  type SettingValues,
} from '../settings/form.ts';
import { resolveSections } from '../settings/sections.ts';
import { MASKED_SECRET, type SettingValue } from '../types/content.ts';

export interface SettingsFormProps {
  /**
   * Se invoca tras guardar con éxito, después de invalidar la caché de
   * React Query (el formulario ya muestra su propio mensaje de confirmación).
   */
  onSaved?: () => void;
}

interface TestResult {
  ok: boolean;
  message: string;
}

const MULTILINE_KEYS: ReadonlySet<string> = new Set(['seo.robots_txt']);

const NUMERIC_KEY_SUFFIXES = ['.port', '.posts_per_page', '_port', '_per_page', '.max_size_mb'];

function isBooleanSetting(s: SettingValue): boolean {
  return s.value === 'true' || s.value === 'false' || s.key.endsWith('.enabled');
}

function isNumericSetting(s: SettingValue): boolean {
  return NUMERIC_KEY_SUFFIXES.some((suffix) => s.key.endsWith(suffix));
}

function isMultilineSetting(s: SettingValue): boolean {
  return MULTILINE_KEYS.has(s.key);
}

/**
 * Formulario de configuración del sitio (`/admin/settings`).
 * Mobile-First: pestañas verticales en escritorio (`start`) y horizontales
 * desplazables en móvil (`top`, < 768px).
 */
export function SettingsForm({ onSaved }: SettingsFormProps) {
  const screens = Grid.useBreakpoint();
  const { data, isLoading, error, refetch } = useSettings();
  const updateMutation = useUpdateSettings();
  const testMutation = useTestSettings();

  const [values, setValues] = useState<SettingValues>({});
  const [touchedSecrets, setTouchedSecrets] = useState<ReadonlySet<string>>(() => new Set());
  const [saveError, setSaveError] = useState<string | null>(null);
  const [saved, setSaved] = useState(false);
  const [pendingTest, setPendingTest] = useState<string | null>(null);
  const [testResults, setTestResults] = useState<Record<string, TestResult | null>>({});

  const settings = useMemo(() => flattenSettings(data?.categories), [data]);
  const settingsByKey = useMemo(
    () => new Map(settings.map((s) => [s.key, s] as const)),
    [settings],
  );
  const sections = useMemo(() => resolveSections(data?.categories ?? {}), [data]);

  // Sembrar/reescribir el formulario cuando llegan (o se refrescan) los datos.
  useEffect(() => {
    if (!data) return;
    setValues(initialSettingsValues(flattenSettings(data.categories)));
    setTouchedSecrets(new Set());
  }, [data]);

  // antd v6: `tabPosition` está deprecado; `tabPlacement` usa propiedades
  // lógicas ('start' ≈ left en LTR). `screens.md ?? true`: en el primer render
  // `useBreakpoint()` aún no ha resuelto ningún matchMedia (screens === {});
  // asumir escritorio evita el flicker antes de pasar a pestañas superiores.
  const tabPlacement = (screens.md ?? true) ? 'start' : 'top';

  if (isLoading) {
    return (
      <div>
        <PageHeader
          title="Configuración"
          description="Ajustes del sitio agrupados por sección. Los secretos se muestran enmascarados."
        />
        <div role="status" aria-busy="true" aria-label="Cargando configuración">
          <Skeleton active paragraph={{ rows: 8 }} />
        </div>
      </div>
    );
  }

  if (error) {
    return (
      <div>
        <PageHeader
          title="Configuración"
          description="Ajustes del sitio agrupados por sección. Los secretos se muestran enmascarados."
        />
        <Alert
          type="error"
          showIcon
          title="No se pudo cargar la configuración"
          description={error.message}
          action={
            <Button size="small" onClick={() => void refetch()}>
              Reintentar
            </Button>
          }
        />
      </div>
    );
  }

  const setValue = (key: string, value: string) => {
    setValues((prev) => ({ ...prev, [key]: value }));
  };

  const touchSecret = (key: string, value: string) => {
    setTouchedSecrets((prev) => {
      const next = new Set(prev);
      next.add(key);
      return next;
    });
    setValues((prev) => ({ ...prev, [key]: value }));
  };

  const handleSave = () => {
    setSaveError(null);
    setSaved(false);
    const payload = buildSettingsPayload(settings, values, touchedSecrets);
    updateMutation.mutate(payload, {
      onSuccess: () => {
        setSaved(true);
        setTouchedSecrets(new Set());
        onSaved?.();
      },
      onError: (err) => {
        setSaveError(err.message || 'No se pudieron guardar los ajustes');
      },
    });
  };

  const handleTest = (category: string) => {
    setPendingTest(category);
    setTestResults((prev) => ({ ...prev, [category]: null }));
    const payload = buildTestPayload(category, settingsByKey, values, touchedSecrets);
    testMutation.mutate(
      { category, values: payload },
      {
        onSuccess: (res) => {
          setTestResults((prev) => ({
            ...prev,
            [category]: {
              ok: res.ok,
              message: res.ok ? 'Conexión correcta' : (res.error ?? 'Prueba fallida'),
            },
          }));
        },
        onError: (err) => {
          setTestResults((prev) => ({
            ...prev,
            [category]: { ok: false, message: err.message || 'No se pudo ejecutar la prueba' },
          }));
        },
        onSettled: () => {
          setPendingTest(null);
        },
      },
    );
  };

  const isEmpty = sections.length === 0;
  const saving = updateMutation.isPending;

  return (
    <div>
      <Space orientation="vertical" size="middle" style={{ width: '100%' }}>
        <PageHeader
          title="Configuración"
          description="Ajustes del sitio agrupados por sección. Los secretos se muestran enmascarados."
          extra={
            <Button type="primary" onClick={handleSave} loading={saving} disabled={saving || isEmpty}>
              Guardar
            </Button>
          }
        />

        {saveError && <Alert type="error" showIcon title={saveError} />}
        {saved && <Alert type="success" showIcon title="Ajustes guardados" />}

        {isEmpty ? (
          <Typography.Text type="secondary">No hay ajustes disponibles.</Typography.Text>
        ) : (
          <Tabs
            tabPlacement={tabPlacement}
            items={sections.map((section) => ({
              key: section.key,
              label: section.label,
              children: (
                <div style={{ width: '100%' }}>
                  {section.categories.map((group) => (
                    <div key={group.category} style={{ maxWidth: 720 }}>
                      {section.categories.length > 1 && (
                        <Typography.Title
                          level={5}
                          style={{ marginTop: 0, marginBottom: 16 }}
                        >
                          {group.label}
                        </Typography.Title>
                      )}
                      {group.items.map((s) => {
                        const label = labelFor(s.key);
                        const tooltip = tooltipFor(s.key);
                        const secretTouched = touchedSecrets.has(s.key);
                        const current =
                          values[s.key] ?? (s.is_secret ? '' : (s.value ?? ''));
                        return (
                          <FormField
                            key={s.key}
                            label={label}
                            htmlFor={s.key}
                            tooltip={tooltip}
                            headerRight={
                              s.is_secret ? (
                                <Tag color={s.has_value ? 'green' : 'default'}>
                                  {s.has_value ? 'Guardado' : 'Sin guardar'}
                                </Tag>
                              ) : undefined
                            }
                          >
                            {s.is_secret ? (
                              <Input.Password
                                id={s.key}
                                value={secretTouched ? current : ''}
                                onChange={(e) => touchSecret(s.key, e.target.value)}
                                placeholder={s.has_value ? (s.masked ?? MASKED_SECRET) : 'Sin valor'}
                                autoComplete="off"
                              />
                            ) : isBooleanSetting(s) ? (
                              <div>
                                <Switch
                                  id={s.key}
                                  checked={current === 'true'}
                                  onChange={(checked) =>
                                    setValue(s.key, checked ? 'true' : 'false')
                                  }
                                />
                              </div>
                            ) : isMultilineSetting(s) ? (
                              <Input.TextArea
                                id={s.key}
                                rows={6}
                                value={current}
                                onChange={(e) => setValue(s.key, e.target.value)}
                              />
                            ) : isNumericSetting(s) ? (
                              <InputNumber
                                id={s.key}
                                style={{ width: '100%' }}
                                value={current === '' ? null : Number(current)}
                                onChange={(n) => setValue(s.key, n === null ? '' : String(n))}
                              />
                            ) : (
                              <Input
                                id={s.key}
                                value={current}
                                onChange={(e) => setValue(s.key, e.target.value)}
                              />
                            )}
                          </FormField>
                        );
                      })}
                      {isIntegrationCategory(group.category) && (
                        <Space orientation="vertical" size="small" style={{ width: '100%' }}>
                          <Button
                            onClick={() => handleTest(group.category)}
                            loading={pendingTest === group.category}
                          >
                            {`Probar ${categoryLabel(group.category)}`}
                          </Button>
                          {testResults[group.category] && (
                            <Alert
                              type={testResults[group.category]?.ok ? 'success' : 'error'}
                              title={testResults[group.category]?.message}
                              showIcon
                            />
                          )}
                        </Space>
                      )}
                    </div>
                  ))}
                </div>
              ),
            }))}
          />
        )}
      </Space>
    </div>
  );
}

export default SettingsForm;
