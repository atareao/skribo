import {
  Alert,
  Button,
  Empty,
  Input,
  Modal,
  Popconfirm,
  Space,
  Tag,
  Tabs,
  Tooltip,
  message,
  theme,
} from 'antd';
import { useCallback, useEffect, useRef, useState } from 'react';
import { Link, useBlocker, useNavigate, useParams } from 'react-router-dom';
import PageHeader from '../components/PageHeader.tsx';
import FormField from '../components/FormField.tsx';
import {
  activateCssTheme,
  deleteCssTheme,
  getCssTheme,
  listCssThemeVersions,
  resetCssTheme,
  restoreCssThemeVersion,
  saveCssTheme,
} from '../api/cssThemes';
import type { CssThemeDetail, CssThemeVersion } from '../types/cssThemes';
import { useUnsavedChangesWarning } from '../hooks/useDraftAutosave.ts';
import { errorMessage, formatDate, formatVersion } from './template-helpers.ts';
import { buildPreviewDoc } from './css-theme-helpers.ts';

export default function CssThemeEdit() {
  const { token } = theme.useToken();
  const navigate = useNavigate();
  const { name: routeName } = useParams<{ name: string }>();
  const name = routeName ?? '';

  const [detail, setDetail] = useState<CssThemeDetail | null>(null);
  const [cssContent, setCssContent] = useState('');
  const [loadedCssContent, setLoadedCssContent] = useState('');
  const [note, setNote] = useState('');
  const [versions, setVersions] = useState<CssThemeVersion[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [previewHtml, setPreviewHtml] = useState<string | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const [saving, setSaving] = useState(false);
  const [busyVersion, setBusyVersion] = useState<number | null>(null);
  const [resetting, setResetting] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [activatingName, setActivatingName] = useState<string | null>(null);
  const [activeTab, setActiveTab] = useState<'source' | 'preview'>('source');

  const isDirty = detail !== null && cssContent !== loadedCssContent;
  const isDirtyRef = useRef(false);
  useEffect(() => {
    isDirtyRef.current = isDirty;
  }, [isDirty]);
  const blocker = useBlocker(() => isDirtyRef.current);
  useUnsavedChangesWarning(isDirty);

  // Refs de concurrencia: requestId descarta respuestas obsoletas;
  // cssContentRef/loadedCssContentRef detectan ediciones durante peticiones en vuelo.
  const requestRef = useRef(0);
  const cssContentRef = useRef('');
  const loadedCssContentRef = useRef('');
  const loadedNameRef = useRef<string | null>(null);

  useEffect(() => {
    return () => {
      requestRef.current += 1;
    };
  }, []);

  const updateLoadedCssContent = useCallback((value: string) => {
    loadedCssContentRef.current = value;
    setLoadedCssContent(value);
    isDirtyRef.current = cssContentRef.current !== value;
  }, []);

  const updateCssContent = useCallback((value: string) => {
    cssContentRef.current = value;
    setCssContent(value);
    isDirtyRef.current = value !== loadedCssContentRef.current;
  }, []);

  const loadDetail = useCallback(async (targetName: string) => {
    const requestId = requestRef.current + 1;
    requestRef.current = requestId;
    setLoading(true);
    setLoadError(null);
    setSaveError(null);
    setPreviewError(null);
    setPreviewHtml(null);
    setNote('');
    setDetail(null);
    setVersions([]);
    loadedNameRef.current = targetName;
    try {
      const [data, versionList] = await Promise.all([
        getCssTheme(targetName),
        listCssThemeVersions(targetName),
      ]);
      if (requestRef.current !== requestId) return;
      loadedNameRef.current = data.name;
      setDetail(data);
      cssContentRef.current = data.css_content;
      loadedCssContentRef.current = data.css_content;
      setCssContent(data.css_content);
      setLoadedCssContent(data.css_content);
      isDirtyRef.current = false;
      setVersions(versionList);
    } catch (err) {
      if (requestRef.current !== requestId) return;
      setDetail(null);
      loadedNameRef.current = null;
      cssContentRef.current = '';
      loadedCssContentRef.current = '';
      setCssContent('');
      setLoadedCssContent('');
      isDirtyRef.current = false;
      setVersions([]);
      setLoadError(errorMessage(err, 'Error al cargar el tema CSS'));
    } finally {
      if (requestRef.current === requestId) {
        setLoading(false);
      }
    }
  }, []);

  useEffect(() => {
    if (!name) {
      setLoading(false);
      setLoadError('Nombre de tema CSS no válido');
      return;
    }
    void loadDetail(name);
  }, [name, loadDetail]);

  const reloadAfterMutation = useCallback(
    async (targetName: string, savedCssContent: string) => {
      // Si el usuario editó durante la espera, no pisamos su buffer.
      if (isDirtyRef.current || cssContentRef.current !== savedCssContent) {
        return;
      }
      const requestId = requestRef.current + 1;
      requestRef.current = requestId;
      setLoading(true);
      setLoadError(null);
      try {
        const [data, versionList] = await Promise.all([
          getCssTheme(targetName),
          listCssThemeVersions(targetName),
        ]);
        if (requestRef.current !== requestId) return;
        if (isDirtyRef.current || cssContentRef.current !== savedCssContent) return;
        setDetail(data);
        cssContentRef.current = data.css_content;
        loadedCssContentRef.current = data.css_content;
        setCssContent(data.css_content);
        setLoadedCssContent(data.css_content);
        isDirtyRef.current = false;
        setVersions(versionList);
      } catch (err) {
        if (requestRef.current !== requestId) return;
        // El guardado ya ocurrió; no invalidamos el editor actual.
        setLoadError(errorMessage(err, 'Error al recargar el tema CSS'));
      } finally {
        if (requestRef.current === requestId) {
          setLoading(false);
        }
      }
    },
    [],
  );

  const handleSave = useCallback(async () => {
    if (!detail || loading) return;
    if (!cssContentRef.current.trim()) {
      setSaveError('El CSS no puede estar vacío');
      return;
    }
    const targetName = detail.name;
    const payloadCssContent = cssContentRef.current;
    setSaving(true);
    setSaveError(null);
    try {
      await saveCssTheme(targetName, {
        css_content: payloadCssContent,
        ...(note.trim() ? { note: note.trim() } : {}),
      });
      // Marcar limpio solo si el usuario no siguió editando durante el guardado.
      if (cssContentRef.current === payloadCssContent) {
        updateLoadedCssContent(payloadCssContent);
        setNote('');
      }
      void message.success('Tema CSS guardado');
      await reloadAfterMutation(targetName, payloadCssContent);
    } catch (err) {
      setSaveError(errorMessage(err, 'Error al guardar el tema CSS'));
    } finally {
      setSaving(false);
    }
  }, [detail, loading, note, reloadAfterMutation, updateLoadedCssContent]);

  const handlePreview = useCallback(async () => {
    if (!detail || loading) return;
    const targetName = detail.name;
    setPreviewing(true);
    setPreviewError(null);
    try {
      const previewDoc = buildPreviewDoc(cssContentRef.current);
      // Solo aplica si seguimos en el mismo tema cargado.
      if (loadedNameRef.current !== targetName) return;
      setPreviewHtml(previewDoc);
      setActiveTab('preview');
    } catch (err) {
      if (loadedNameRef.current !== targetName) return;
      setPreviewHtml(null);
      setPreviewError(errorMessage(err, 'Error al generar la vista previa'));
    } finally {
      setPreviewing(false);
    }
  }, [detail, loading]);

  const handleRestore = useCallback(
    async (version: CssThemeVersion) => {
      if (!detail || loading) return;
      const targetName = detail.name;
      setBusyVersion(version.version);
      setSaveError(null);
      try {
        await restoreCssThemeVersion(targetName, version.version);
        void message.success(`Versión ${version.version} restaurada`);
        // La restauración descarta explícitamente los cambios locales.
        isDirtyRef.current = false;
        cssContentRef.current = '';
        loadedCssContentRef.current = '';
        await loadDetail(targetName);
      } catch (err) {
        setSaveError(errorMessage(err, 'Error al restaurar la versión'));
      } finally {
        setBusyVersion(null);
      }
    },
    [detail, loadDetail, loading],
  );

  const handleReset = useCallback(async () => {
    if (!detail || loading) return;
    const targetName = detail.name;
    setResetting(true);
    setSaveError(null);
    try {
      await resetCssTheme(targetName);
      void message.success('Tema CSS restablecido al original embebido');
      // Reset explícito: descarta cambios locales tras confirmación.
      isDirtyRef.current = false;
      cssContentRef.current = '';
      loadedCssContentRef.current = '';
      await loadDetail(targetName);
    } catch (err) {
      setSaveError(errorMessage(err, 'Error al restablecer el tema CSS'));
    } finally {
      setResetting(false);
    }
  }, [detail, loadDetail, loading]);

  const handleActivate = useCallback(
    async (targetName: string) => {
      // No perder cambios sin guardar: loadDetail recarga y pisa el buffer.
      if (isDirtyRef.current) {
        const confirmed = await new Promise<boolean>((resolve) => {
          Modal.confirm({
            title: 'Tienes cambios sin guardar',
            content:
              'Si activas ahora, los cambios sin guardar del editor se descartarán al recargar. ¿Continuar?',
            okText: 'Descartar y activar',
            cancelText: 'Quedarme',
            onOk: () => resolve(true),
            onCancel: () => resolve(false),
          });
        });
        if (!confirmed) return;
      }
      setActivatingName(targetName);
      try {
        await activateCssTheme(targetName);
        void message.success('Tema CSS activado');
        await loadDetail(targetName);
      } catch (err) {
        void message.error(errorMessage(err, 'Error al activar el tema CSS'));
      } finally {
        setActivatingName(null);
      }
    },
    [loadDetail],
  );

  const handleDelete = useCallback(async () => {
    if (!detail || loading) return;
    const targetName = detail.name;
    setDeleting(true);
    try {
      await deleteCssTheme(targetName);
      isDirtyRef.current = false;
      void message.success('Tema CSS borrado');
      navigate('/admin/css-themes');
    } catch (err) {
      setSaveError(errorMessage(err, 'Error al borrar el tema CSS'));
    } finally {
      setDeleting(false);
    }
  }, [detail, loading, navigate]);

  if (loadError && !detail) {
    return (
      <div>
        <PageHeader title="Editar tema CSS" />
        <Alert
          type="error"
          title={loadError}
          showIcon
          style={{ marginBottom: token.margin }}
        />
        <Link to="/admin/css-themes">Volver a la lista de temas CSS</Link>
      </div>
    );
  }

  return (
    <div>
      <PageHeader
        title={detail ? `Tema CSS: ${detail.name}` : 'Editar tema CSS'}
        description="Los cambios se guardan como una nueva versión y el original embebido queda siempre disponible."
        extra={<Link to="/admin/css-themes">Volver a la lista de temas CSS</Link>}
      />

      {loadError ? (
        <Alert type="error" title={loadError} showIcon style={{ marginBottom: token.margin }} />
      ) : null}

      {detail ? (
        <div>
          <Space align="center" wrap style={{ marginBottom: token.margin }}>
            <strong>{detail.name}</strong>
            {detail.is_active ? <Tag color="green">Activo</Tag> : <Tag>Inactivo</Tag>}
            {detail.is_embedded ? <Tag color="blue">Embebido</Tag> : <Tag color="purple">Ad-hoc</Tag>}
            <span style={{ color: token.colorTextSecondary }}>
              Versión {formatVersion(detail.version)} · Actualizada {formatDate(detail.updated_at)}
            </span>
          </Space>

          {saveError ? (
            <div id="css-theme-save-error">
              <Alert
                type="error"
                title={saveError}
                showIcon
                role="alert"
                style={{ marginBottom: token.margin }}
              />
            </div>
          ) : null}

          {isDirty ? (
            <Alert
              type="warning"
              title="Tienes cambios sin guardar"
              showIcon
              style={{ marginBottom: token.margin }}
            />
          ) : (
            <Alert
              type="info"
              title="Sin cambios pendientes"
              showIcon
              style={{ marginBottom: token.margin }}
            />
          )}

          {previewError ? (
            <Alert
              type="error"
              title={previewError}
              showIcon
              role="alert"
              style={{ marginBottom: token.marginLG }}
            />
          ) : null}

          <Tabs
            activeKey={activeTab}
            onChange={(key) => setActiveTab(key as 'source' | 'preview')}
            items={[
              {
                key: 'source',
                label: `Código fuente`,
                children: (
                  <div>
                    <FormField
                      label={`CSS de ${detail.name}`}
                      htmlFor="css-theme-source"
                      extra={
                        <span style={{ color: token.colorTextSecondary }}>
                          Sintaxis CSS. Guardar valida y publica una nueva versión.
                        </span>
                      }
                    >
                      <Input.TextArea
                        id="css-theme-source"
                        aria-label={`CSS de ${detail.name}`}
                        value={cssContent}
                        rows={14}
                        disabled={loading}
                        status={saveError ? 'error' : undefined}
                        aria-invalid={saveError ? true : undefined}
                        aria-describedby={saveError ? 'css-theme-save-error' : undefined}
                        style={{ fontFamily: token.fontFamilyCode }}
                        onChange={(e) => updateCssContent(e.target.value)}
                      />
                    </FormField>

                    <FormField label="Nota (opcional)" htmlFor="css-theme-note">
                      <Input
                        id="css-theme-note"
                        aria-label="Nota (opcional)"
                        placeholder="Descripción del cambio"
                        value={note}
                        onChange={(e) => setNote(e.target.value)}
                      />
                    </FormField>

                    <Space wrap style={{ marginBottom: token.marginLG }}>
                      <Button
                        type="primary"
                        loading={saving}
                        disabled={loading || saving}
                        onClick={() => void handleSave()}
                      >
                        Guardar
                      </Button>
                      <Button loading={previewing} disabled={loading} onClick={() => void handlePreview()}>
                        Vista previa
                      </Button>
                      {detail.is_embedded ? (
                        <Popconfirm
                          title="¿Restablecer al original embebido?"
                          description="Se publicará una nueva versión con el CSS embebido actual. El historial se conserva."
                          okText="Sí, restablecer"
                          cancelText="Cancelar"
                          okButtonProps={{ danger: true, loading: resetting }}
                          onConfirm={() => handleReset()}
                        >
                          <Button danger loading={resetting} disabled={loading}>
                            Restablecer original
                          </Button>
                        </Popconfirm>
                      ) : (
                        <Tooltip title="Solo disponible para temas embebidos">
                          <span>
                            <Button danger disabled>
                              Restablecer original
                            </Button>
                          </span>
                        </Tooltip>
                      )}
                      {detail.is_active ? (
                        <Tooltip title="Ya está activo">
                          <span>
                            <Button disabled aria-label={`Activar ${detail.name}`}>
                              Activar
                            </Button>
                          </span>
                        </Tooltip>
                      ) : (
                        <Button
                          aria-label={`Activar ${detail.name}`}
                          loading={activatingName === detail.name}
                          disabled={loading}
                          onClick={() => void handleActivate(detail.name)}
                        >
                          Activar
                        </Button>
                      )}
                      {detail.is_embedded ? (
                        <Tooltip title="Tema embebido: no se puede borrar">
                          <span>
                            <Button danger disabled aria-label={`Borrar ${detail.name}`}>
                              Borrar
                            </Button>
                          </span>
                        </Tooltip>
                      ) : (
                        <Popconfirm
                          title={`¿Borrar ${detail.name}?`}
                          description="Se eliminará el tema CSS. Se conservará el historial pero el tema dejará de estar disponible."
                          okText="Sí, borrar"
                          cancelText="Cancelar"
                          okButtonProps={{ danger: true, loading: deleting }}
                          onConfirm={() => void handleDelete()}
                        >
                          <Button danger aria-label={`Borrar ${detail.name}`} loading={deleting}>
                            Borrar
                          </Button>
                        </Popconfirm>
                      )}
                    </Space>
                  </div>
                ),
              },
              {
                key: 'preview',
                label: 'Vista previa',
                children: (
                  <div>
                    {previewError ? (
                      <Alert
                        type="error"
                        title={previewError}
                        showIcon
                        role="alert"
                        style={{ marginBottom: token.marginLG }}
                      />
                    ) : null}

                    {previewHtml !== null ? (
                      <div style={{ marginBottom: token.marginLG }}>
                        <div style={{ marginBottom: token.marginXS, fontWeight: 600 }}>
                          Vista previa de {detail.name}
                        </div>
                        <iframe
                          title={`Vista previa de ${detail.name}`}
                          sandbox=""
                          srcDoc={previewHtml ?? undefined}
                          style={{
                            width: '100%',
                            minHeight: 320,
                            border: `1px solid ${token.colorBorder}`,
                            borderRadius: token.borderRadius,
                            background: 'transparent',
                          }}
                        />
                      </div>
                    ) : (
                      <Empty
                        image={Empty.PRESENTED_IMAGE_SIMPLE}
                        description="Genera la vista previa primero"
                        style={{ marginTop: token.marginLG, marginBottom: token.marginLG }}
                      >
                        <Button type="primary" loading={previewing} disabled={loading} onClick={() => void handlePreview()}>
                          Generar vista previa
                        </Button>
                      </Empty>
                    )}
                  </div>
                ),
              },
            ]}
          />

          <div>
            <div style={{ marginBottom: token.marginXS, fontWeight: 600 }}>
              Historial de versiones
            </div>
            {versions.length === 0 ? (
              <Empty description="Sin versiones guardadas" />
            ) : (
              <Space orientation="vertical" size="small" style={{ width: '100%' }}>
                {versions.map((version) => (
                  <Space key={version.version} wrap align="center">
                    <span>
                      Versión {version.version}
                      {version.created_at ? ` · ${version.created_at}` : ''}
                      {version.note ? ` · ${version.note}` : ''}
                      {version.created_by ? ` · ${version.created_by}` : ''}
                    </span>
                    <Popconfirm
                      title={`¿Restaurar la versión ${version.version}?`}
                      description={
                        isDirty
                          ? 'Tienes cambios sin guardar en el editor: se descartarán y se publicará la versión restaurada como nueva versión.'
                          : 'Se publicará la versión restaurada como una nueva versión. El historial se conserva.'
                      }
                      okText="Sí, restaurar"
                      cancelText="Cancelar"
                      okButtonProps={{ danger: true, loading: busyVersion === version.version }}
                      onConfirm={() => handleRestore(version)}
                    >
                      <Button
                        size="small"
                        aria-label={`Restaurar versión ${version.version} de ${detail.name}`}
                        loading={busyVersion === version.version}
                        disabled={loading}
                      >
                        Restaurar
                      </Button>
                    </Popconfirm>
                  </Space>
                ))}
              </Space>
            )}
          </div>

          {detail.is_embedded ? (
            <div style={{ marginTop: token.marginLG }}>
              {detail.embedded_source != null ? (
                <FormField label="Original embebido" htmlFor="css-theme-embedded-source">
                  <Input.TextArea
                    id="css-theme-embedded-source"
                    aria-label={`Original embebido de ${detail.name}`}
                    value={detail.embedded_source ?? ''}
                    rows={8}
                    readOnly
                    disabled={loading}
                    style={{ fontFamily: token.fontFamilyCode }}
                  />
                </FormField>
              ) : (
                // `embedded_source` lo devuelve el backend (original embebido; para
                // `global`, el contenido de `main.css`). Es null en temas ad-hoc.
                <Alert
                  type="info"
                  title="Original embebido: No disponible"
                  showIcon
                  style={{ marginTop: token.marginLG }}
                />
              )}
            </div>
          ) : null}
        </div>
      ) : loading ? (
        <div style={{ color: token.colorTextSecondary }}>Cargando tema CSS…</div>
      ) : null}

      <Modal
        title="Cambios sin guardar"
        open={blocker.state === 'blocked'}
        okText="Salir sin guardar"
        cancelText="Quedarme"
        onOk={() => blocker.proceed?.()}
        onCancel={() => blocker.reset?.()}
      >
        <p>Tienes cambios sin guardar. Si sales ahora, se perderán.</p>
      </Modal>
    </div>
  );
}