import {
  Alert,
  Button,
  Empty,
  Input,
  Modal,
  Popconfirm,
  Space,
  Tag,
  Tooltip,
  message,
  theme,
} from 'antd';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Link, useBlocker, useNavigate, useParams } from 'react-router-dom';
import PageHeader from '../components/PageHeader.tsx';
import FormField from '../components/FormField.tsx';
import {
  deleteTemplate,
  getTemplate,
  listTemplateVersions,
  previewTemplate,
  resetTemplate,
  restoreTemplateVersion,
  saveTemplate,
} from '../api/templates';
import type { TemplateDetail, TemplateVersion } from '../types/templates';
import { useUnsavedChangesWarning } from '../hooks/useDraftAutosave.ts';
import { errorMessage, formatDate, formatVersion } from './template-helpers.ts';

const PREVIEW_BASE_STYLES =
  '<meta name="color-scheme" content="light dark">' +
  '<style>html,body{background:transparent}</style>';

/**
 * La vista previa va en un iframe sandboxado (origen opaco): el
 * <link href="/static/css/main.css"> de la plantilla no carga y el
 * documento quedaría con el fondo blanco por defecto del navegador.
 * Inyectar esta base como primer contenido del <head> deja el fondo
 * transparente (se ve el del panel, claro u oscuro) y permite a los
 * controles/scrollbars seguir el esquema preferido. Al ir antes que
 * cualquier CSS de la plantilla, el CSS real —cuando sí cargue— gana
 * simplemente por orden posterior en la cascada.
 */
function withPreviewBaseStyles(html: string): string {
  const headMatch = /<head[^>]*>/i.exec(html);
  if (headMatch) {
    const index = headMatch.index + headMatch[0].length;
    return html.slice(0, index) + PREVIEW_BASE_STYLES + html.slice(index);
  }
  const htmlMatch = /<html[^>]*>/i.exec(html);
  if (htmlMatch) {
    const index = htmlMatch.index + htmlMatch[0].length;
    return `${html.slice(0, index)}<head>${PREVIEW_BASE_STYLES}</head>${html.slice(index)}`;
  }
  const doctypeMatch = /<!doctype[^>]*>/i.exec(html);
  if (doctypeMatch) {
    const index = doctypeMatch.index + doctypeMatch[0].length;
    return html.slice(0, index) + PREVIEW_BASE_STYLES + html.slice(index);
  }
  return PREVIEW_BASE_STYLES + html;
}

export default function TemplateEdit() {
  const { token } = theme.useToken();
  const navigate = useNavigate();
  const { name: routeName } = useParams<{ name: string }>();
  const name = routeName ?? '';

  const [detail, setDetail] = useState<TemplateDetail | null>(null);
  const [source, setSource] = useState('');
  const [loadedSource, setLoadedSource] = useState('');
  const [note, setNote] = useState('');
  const [slug, setSlug] = useState('');
  const [versions, setVersions] = useState<TemplateVersion[]>([]);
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

  const isDirty = detail !== null && source !== loadedSource;
  const isDirtyRef = useRef(false);
  useEffect(() => {
    isDirtyRef.current = isDirty;
  }, [isDirty]);
  const blocker = useBlocker(() => isDirtyRef.current);
  useUnsavedChangesWarning(isDirty);

  // Refs de concurrencia: requestId descarta respuestas obsoletas;
  // sourceRef/loadedSourceRef detectan ediciones durante peticiones en vuelo.
  const requestRef = useRef(0);
  const sourceRef = useRef('');
  const loadedSourceRef = useRef('');
  const loadedNameRef = useRef<string | null>(null);

  useEffect(() => {
    return () => {
      requestRef.current += 1;
    };
  }, []);

  const updateLoadedSource = useCallback((value: string) => {
    loadedSourceRef.current = value;
    setLoadedSource(value);
    isDirtyRef.current = sourceRef.current !== value;
  }, []);

  const updateSource = useCallback((value: string) => {
    sourceRef.current = value;
    setSource(value);
    isDirtyRef.current = value !== loadedSourceRef.current;
  }, []);

  const loadDetail = useCallback(async (targetName: string) => {
    const requestId = requestRef.current + 1;
    requestRef.current = requestId;
    setLoading(true);
    setLoadError(null);
    setSaveError(null);
    setPreviewError(null);
    setPreviewHtml(null);
    setSlug('');
    setNote('');
    setDetail(null);
    setVersions([]);
    loadedNameRef.current = targetName;
    try {
      const [data, versionList] = await Promise.all([
        getTemplate(targetName),
        listTemplateVersions(targetName),
      ]);
      if (requestRef.current !== requestId) return;
      loadedNameRef.current = data.name;
      setDetail(data);
      sourceRef.current = data.source;
      loadedSourceRef.current = data.source;
      setSource(data.source);
      setLoadedSource(data.source);
      isDirtyRef.current = false;
      setVersions(versionList);
    } catch (err) {
      if (requestRef.current !== requestId) return;
      setDetail(null);
      loadedNameRef.current = null;
      sourceRef.current = '';
      loadedSourceRef.current = '';
      setSource('');
      setLoadedSource('');
      isDirtyRef.current = false;
      setVersions([]);
      setLoadError(errorMessage(err, 'Error al cargar la plantilla'));
    } finally {
      if (requestRef.current === requestId) {
        setLoading(false);
      }
    }
  }, []);

  useEffect(() => {
    if (!name) {
      setLoading(false);
      setLoadError('Nombre de plantilla no válido');
      return;
    }
    void loadDetail(name);
  }, [name, loadDetail]);

  const reloadAfterMutation = useCallback(
    async (targetName: string, savedSource: string) => {
      // Si el usuario editó durante la espera, no pisamos su buffer.
      if (isDirtyRef.current || sourceRef.current !== savedSource) {
        return;
      }
      const requestId = requestRef.current + 1;
      requestRef.current = requestId;
      setLoading(true);
      setLoadError(null);
      try {
        const [data, versionList] = await Promise.all([
          getTemplate(targetName),
          listTemplateVersions(targetName),
        ]);
        if (requestRef.current !== requestId) return;
        if (isDirtyRef.current || sourceRef.current !== savedSource) return;
        setDetail(data);
        sourceRef.current = data.source;
        loadedSourceRef.current = data.source;
        setSource(data.source);
        setLoadedSource(data.source);
        isDirtyRef.current = false;
        setVersions(versionList);
      } catch (err) {
        if (requestRef.current !== requestId) return;
        // El guardado ya ocurrió; no invalidamos el editor actual.
        setLoadError(errorMessage(err, 'Error al recargar la plantilla'));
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
    const targetName = detail.name;
    const payloadSource = sourceRef.current;
    setSaving(true);
    setSaveError(null);
    try {
      await saveTemplate(targetName, {
        source: payloadSource,
        ...(note.trim() ? { note: note.trim() } : {}),
      });
      // Marcar limpio solo si el usuario no siguió editando durante el guardado.
      if (sourceRef.current === payloadSource) {
        updateLoadedSource(payloadSource);
        setNote('');
      }
      void message.success('Plantilla guardada');
      await reloadAfterMutation(targetName, payloadSource);
    } catch (err) {
      setSaveError(errorMessage(err, 'Error al guardar la plantilla'));
    } finally {
      setSaving(false);
    }
  }, [detail, loading, note, reloadAfterMutation, updateLoadedSource]);

  const handlePreview = useCallback(async () => {
    if (!detail || loading) return;
    const targetName = detail.name;
    setPreviewing(true);
    setPreviewError(null);
    try {
      const trimmedSlug = slug.trim();
      const result = await previewTemplate(targetName, {
        source: sourceRef.current,
        ...(trimmedSlug ? { slug: trimmedSlug } : {}),
      });
      // Solo aplica si seguimos en la misma plantilla cargada.
      if (loadedNameRef.current !== targetName) return;
      setPreviewHtml(result.html);
    } catch (err) {
      if (loadedNameRef.current !== targetName) return;
      setPreviewHtml(null);
      setPreviewError(errorMessage(err, 'Error al generar la vista previa'));
    } finally {
      setPreviewing(false);
    }
  }, [detail, loading, slug]);

  const handleRestore = useCallback(
    async (version: TemplateVersion) => {
      if (!detail || loading) return;
      const targetName = detail.name;
      setBusyVersion(version.version);
      setSaveError(null);
      try {
        await restoreTemplateVersion(targetName, version.version);
        void message.success(`Versión ${version.version} restaurada`);
        // La restauración descarta explícitamente los cambios locales.
        isDirtyRef.current = false;
        sourceRef.current = '';
        loadedSourceRef.current = '';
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
      await resetTemplate(targetName);
      void message.success('Plantilla restablecida al original embebido');
      // Reset explícito: descarta cambios locales tras confirmación.
      isDirtyRef.current = false;
      sourceRef.current = '';
      loadedSourceRef.current = '';
      await loadDetail(targetName);
    } catch (err) {
      setSaveError(errorMessage(err, 'Error al restablecer la plantilla'));
    } finally {
      setResetting(false);
    }
  }, [detail, loadDetail, loading]);

  const handleDelete = useCallback(async () => {
    if (!detail || loading) return;
    const targetName = detail.name;
    setDeleting(true);
    try {
      await deleteTemplate(targetName);
      isDirtyRef.current = false;
      void message.success('Plantilla borrada');
      navigate('/admin/templates');
    } catch (err) {
      setSaveError(errorMessage(err, 'Error al borrar la plantilla'));
    } finally {
      setDeleting(false);
    }
  }, [detail, loading, navigate]);

  const slugId = 'template-preview-slug';

  const previewSrcDoc = useMemo(
    () => (previewHtml === null ? null : withPreviewBaseStyles(previewHtml)),
    [previewHtml],
  );

  if (loadError && !detail) {
    return (
      <div>
        <PageHeader title="Editar plantilla" />
        <Alert
          type="error"
          title={loadError}
          showIcon
          style={{ marginBottom: token.margin }}
        />
        <Link to="/admin/templates">Volver a la lista de plantillas</Link>
      </div>
    );
  }

  return (
    <div>
      <PageHeader
        title={detail ? `Plantilla: ${detail.name}` : 'Editar plantilla'}
        description="Los cambios se guardan como una nueva versión y el original embebido queda siempre disponible."
        extra={<Link to="/admin/templates">Volver a la lista de plantillas</Link>}
      />

      {loadError ? (
        <Alert type="error" title={loadError} showIcon style={{ marginBottom: token.margin }} />
      ) : null}

      {detail ? (
        <div>
          <Space align="center" wrap style={{ marginBottom: token.margin }}>
            <strong>{detail.name}</strong>
            {detail.is_custom ? <Tag color="purple">Ad-hoc</Tag> : <Tag>Default</Tag>}
            {detail.modified ? (
              <Tag color="blue">Modificada</Tag>
            ) : detail.is_custom ? null : (
              <Tag>Original</Tag>
            )}
            <span style={{ color: token.colorTextSecondary }}>
              Versión {formatVersion(detail.version)} · Actualizada {formatDate(detail.updated_at)}
            </span>
          </Space>

          {saveError ? (
            <div id="template-save-error">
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

          <FormField
            label={`Código fuente de ${detail.name}`}
            htmlFor="template-source"
            extra={
              <span style={{ color: token.colorTextSecondary }}>
                Sintaxis MiniJinja. Guardar valida la plantilla completa antes de publicar.
              </span>
            }
          >
            <Input.TextArea
              id="template-source"
              aria-label={`Código fuente de ${detail.name}`}
              value={source}
              rows={14}
              disabled={loading}
              status={saveError ? 'error' : undefined}
              aria-invalid={saveError ? true : undefined}
              aria-describedby={saveError ? 'template-save-error' : undefined}
              style={{ fontFamily: token.fontFamilyCode }}
              onChange={(e) => updateSource(e.target.value)}
            />
          </FormField>

          <FormField label="Nota (opcional)" htmlFor="template-note">
            <Input
              id="template-note"
              aria-label="Nota (opcional)"
              placeholder="Descripción del cambio"
              value={note}
              onChange={(e) => setNote(e.target.value)}
            />
          </FormField>

          <FormField
            label="Slug para la vista previa (opcional)"
            htmlFor={slugId}
            extra={
              <span style={{ color: token.colorTextSecondary }}>
                Con slug, la vista previa usa el contenido real; sin slug, una fixture de ejemplo.
              </span>
            }
          >
            <Input
              id={slugId}
              aria-label="Slug para la vista previa (opcional)"
              placeholder="mi-post"
              value={slug}
              onChange={(e) => setSlug(e.target.value)}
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
            {detail.is_custom ? (
              <Tooltip title="Plantilla ad-hoc: sin original embebido para restablecer">
                <span>
                  <Button danger disabled>
                    Restablecer original
                  </Button>
                </span>
              </Tooltip>
            ) : (
              <Popconfirm
                title="¿Restablecer al original embebido?"
                description="Se publicará una nueva versión con el source embebido actual. El historial se conserva."
                okText="Sí, restablecer"
                cancelText="Cancelar"
                okButtonProps={{ danger: true, loading: resetting }}
                onConfirm={() => handleReset()}
              >
                <Button danger loading={resetting} disabled={loading}>
                  Restablecer original
                </Button>
              </Popconfirm>
            )}
            {detail.is_default ? (
              <Tooltip title="Plantilla por defecto">
                <span>
                  <Button danger disabled aria-label={`Borrar ${detail.name}`}>
                    Borrar
                  </Button>
                </span>
              </Tooltip>
            ) : (
              <Popconfirm
                title={`¿Borrar ${detail.name}?`}
                description="Se eliminará la plantilla. Los contenidos que la usen volverán a la plantilla por defecto."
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
                srcDoc={previewSrcDoc ?? undefined}
                style={{
                  width: '100%',
                  minHeight: 320,
                  border: `1px solid ${token.colorBorder}`,
                  borderRadius: token.borderRadius,
                  background: 'transparent',
                }}
              />
            </div>
          ) : null}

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

          {!detail.is_custom ? (
            <div style={{ marginTop: token.marginLG }}>
              <FormField label="Original embebido" htmlFor="template-embedded-source">
                <Input.TextArea
                  id="template-embedded-source"
                  aria-label={`Original embebido de ${detail.name}`}
                  value={detail.embedded_source}
                  rows={8}
                  readOnly
                  disabled={loading}
                  style={{ fontFamily: token.fontFamilyCode }}
                />
              </FormField>
            </div>
          ) : null}
        </div>
      ) : loading ? (
        <div style={{ color: token.colorTextSecondary }}>Cargando plantilla…</div>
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
