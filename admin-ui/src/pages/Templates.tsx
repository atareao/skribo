import {
  Alert,
  Button,
  Empty,
  Input,
  Modal,
  Popconfirm,
  Space,
  Table,
  Tag,
  Tooltip,
  message,
  theme,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { PlusOutlined } from '@ant-design/icons';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useBlocker } from 'react-router-dom';
import PageHeader from '../components/PageHeader.tsx';
import FormField from '../components/FormField.tsx';
import {
  createTemplate,
  deleteTemplate,
  getTemplate,
  listTemplates,
  listTemplateVersions,
  previewTemplate,
  resetTemplate,
  restoreTemplateVersion,
  saveTemplate,
} from '../api/templates';
import type {
  TemplateDetail,
  TemplateSummary,
  TemplateVersion,
} from '../types/templates';
import { useUnsavedChangesWarning } from '../hooks/useDraftAutosave.ts';

/**
 * Extrae el mensaje legible de un error de la API: el cliente lanza el
 * cuerpo crudo, que en este backend es JSON `{"error":"..."}` (también se
 * aceptan `detail`/`message`). Nunca se muestra JSON crudo al usuario.
 */
function errorMessage(err: unknown, fallback: string): string {
  const raw = err instanceof Error ? err.message : fallback;
  if (!raw) return fallback;
  try {
    const parsed = JSON.parse(raw) as { error?: unknown; detail?: unknown; message?: unknown };
    for (const candidate of [parsed.error, parsed.detail, parsed.message]) {
      if (typeof candidate === 'string' && candidate) return candidate;
    }
    return fallback;
  } catch {
    return raw;
  }
}

function formatVersion(value: number | null): string {
  return value === null ? '—' : String(value);
}

function formatDate(value: string | null): string {
  return value ?? '—';
}

const TEMPLATE_NAME_PATTERN = /^[a-z0-9]+(?:[-_][a-z0-9]+)*\.html$/;
const STARTER_SOURCE = '{% extends "base.html" %}\n\n{% block content %}\n{% endblock %}\n';

export default function Templates() {
  const { token } = theme.useToken();
  const [items, setItems] = useState<TemplateSummary[]>([]);
  const [listLoading, setListLoading] = useState(true);
  const [listError, setListError] = useState<string | null>(null);

  const [detail, setDetail] = useState<TemplateDetail | null>(null);
  const [source, setSource] = useState('');
  const [loadedSource, setLoadedSource] = useState('');
  const [note, setNote] = useState('');
  const [slug, setSlug] = useState('');
  const [versions, setVersions] = useState<TemplateVersion[]>([]);
  const [detailLoading, setDetailLoading] = useState(false);
  const [detailError, setDetailError] = useState<string | null>(null);
  const [saveError, setSaveError] = useState<string | null>(null);
  const [previewHtml, setPreviewHtml] = useState<string | null>(null);
  const [previewError, setPreviewError] = useState<string | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const [saving, setSaving] = useState(false);
  const [busyVersion, setBusyVersion] = useState<number | null>(null);
  const [resetting, setResetting] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [newName, setNewName] = useState('');
  const [newSource, setNewSource] = useState(STARTER_SOURCE);
  const [newNameError, setNewNameError] = useState<string | null>(null);
  const [createError, setCreateError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [deletingName, setDeletingName] = useState<string | null>(null);

  const isDirty = detail !== null && source !== loadedSource;

  // Guard de navegación SPA (mismo patrón que PostEditor #63): el ref se
  // sincroniza en efecto y también de forma síncrona en los helpers de
  // source/loadedSource, así el blocker nunca lee un valor atrasado tras
  // guardar o teclear (evita bloqueos fantasma).
  const isDirtyRef = useRef(false);
  useEffect(() => {
    isDirtyRef.current = isDirty;
  }, [isDirty]);
  const blocker = useBlocker(() => isDirtyRef.current);
  useUnsavedChangesWarning(isDirty);

  // Refs de concurrencia: requestId descarta respuestas obsoletas de
  // loadDetail; sourceRef/loadedSourceRef permiten detectar ediciones
  // hechas mientras una petición (guardar/restaurar/reset) está en vuelo;
  // loadedNameRef es la plantilla cuyo detalle está aplicado en pantalla.
  const detailRequestRef = useRef(0);
  const sourceRef = useRef('');
  const loadedSourceRef = useRef('');
  const loadedNameRef = useRef<string | null>(null);
  const [pendingTemplateName, setPendingTemplateName] = useState<string | null>(null);

  useEffect(() => {
    return () => {
      detailRequestRef.current += 1;
    };
  }, []);

  const updateLoadedSource = useCallback((value: string) => {
    loadedSourceRef.current = value;
    setLoadedSource(value);
    isDirtyRef.current = loadedNameRef.current !== null && sourceRef.current !== value;
  }, []);

  const updateSource = useCallback((value: string) => {
    sourceRef.current = value;
    setSource(value);
    isDirtyRef.current =
      loadedNameRef.current !== null && value !== loadedSourceRef.current;
  }, []);

  useEffect(() => {
    let cancelled = false;
    const controller = new AbortController();

    async function fetchList() {
      setListLoading(true);
      setListError(null);
      try {
        const data = await listTemplates(controller.signal);
        if (cancelled) return;
        setItems(data);
      } catch (err) {
        if (cancelled) return;
        if (err instanceof DOMException && err.name === 'AbortError') return;
        setListError(errorMessage(err, 'Error al cargar las plantillas'));
      } finally {
        if (!cancelled) setListLoading(false);
      }
    }

    void fetchList();
    return () => {
      cancelled = true;
      controller.abort();
    };
  }, []);

  const refreshList = useCallback(async () => {
    try {
      setItems(await listTemplates());
      // Un refresco con éxito limpia el error de lista previo (p. ej. un
      // borrado fallido ya superado por una acción posterior con éxito).
      setListError(null);
    } catch {
      // La lista ya cargó una vez; un refresco fallido no debe tumbar el editor.
    }
  }, []);

  const loadDetail = useCallback(
    async (name: string) => {
      const requestId = detailRequestRef.current + 1;
      detailRequestRef.current = requestId;
      loadedNameRef.current = name;
      setDetailLoading(true);
      setDetailError(null);
      setSaveError(null);
      setPreviewError(null);
      setPreviewHtml(null);
      setSlug('');
      setNote('');
      // Limpia el detalle visible mientras carga otro nombre para no dejar
      // un editor "activo" que pertenezca a otra plantilla si la carga falla.
      setDetail((current) => (current?.name === name ? current : null));
      setVersions([]);
      try {
        const [data, versionList] = await Promise.all([
          getTemplate(name),
          listTemplateVersions(name),
        ]);
        if (detailRequestRef.current !== requestId) return;
        setDetail(data);
        loadedNameRef.current = data.name;
        sourceRef.current = data.source;
        loadedSourceRef.current = data.source;
        setSource(data.source);
        setLoadedSource(data.source);
        isDirtyRef.current = false;
        setVersions(versionList);
      } catch (err) {
        if (detailRequestRef.current !== requestId) return;
        // Invalida el detalle mostrado: no debe quedar un editor guardable
        // de una plantilla distinta a la que se intentó cargar.
        setDetail(null);
        sourceRef.current = '';
        loadedSourceRef.current = '';
        setSource('');
        setLoadedSource('');
        isDirtyRef.current = false;
        loadedNameRef.current = null;
        setVersions([]);
        setPreviewHtml(null);
        setPreviewError(null);
        setDetailError(errorMessage(err, 'Error al cargar la plantilla'));
      } finally {
        if (detailRequestRef.current === requestId) {
          setDetailLoading(false);
        }
      }
    },
    [],
  );

  const requestSelectTemplate = useCallback(
    (name: string) => {
      if (detailLoading) return;
      if (loadedNameRef.current === name && detail) return;
      if (isDirtyRef.current) {
        setPendingTemplateName(name);
        return;
      }
      void loadDetail(name);
    },
    [detail, detailLoading, loadDetail],
  );

  const reloadAfterMutation = useCallback(
    async (name: string, savedSource: string) => {
      // Refresca lista en segundo plano; no debe pisar el editor.
      void refreshList();
      // Si el usuario editó durante la espera, no pisamos su buffer.
      if (isDirtyRef.current || sourceRef.current !== savedSource) {
        return;
      }
      const requestId = detailRequestRef.current + 1;
      detailRequestRef.current = requestId;
      loadedNameRef.current = name;
      setDetailLoading(true);
      setDetailError(null);
      try {
        const [data, versionList] = await Promise.all([
          getTemplate(name),
          listTemplateVersions(name),
        ]);
        if (detailRequestRef.current !== requestId) return;
        // Solo aplicar si el usuario no ensució el buffer mientras cargaba
        // y el source visible sigue siendo exactamente el guardado.
        if (isDirtyRef.current || sourceRef.current !== savedSource) return;
        setDetail(data);
        loadedNameRef.current = data.name;
        sourceRef.current = data.source;
        loadedSourceRef.current = data.source;
        setSource(data.source);
        setLoadedSource(data.source);
        isDirtyRef.current = false;
        setVersions(versionList);
      } catch (err) {
        if (detailRequestRef.current !== requestId) return;
        // El guardado/restauración ya ocurrió; no invalidamos el editor
        // actual, solo informamos del fallo de refresco.
        setDetailError(errorMessage(err, 'Error al recargar la plantilla'));
      } finally {
        if (detailRequestRef.current === requestId) {
          setDetailLoading(false);
        }
      }
    },
    [refreshList],
  );

  const handleSave = useCallback(async () => {
    if (!detail || detailLoading) return;
    const targetName = detail.name;
    const payloadSource = sourceRef.current;
    setSaving(true);
    setSaveError(null);
    try {
      await saveTemplate(targetName, {
        source: payloadSource,
        ...(note.trim() ? { note: note.trim() } : {}),
      });
      // Marcar limpio solo si el usuario no siguió editando durante el
      // guardado. Si editó, conservamos su buffer y el estado dirty real.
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
  }, [detail, detailLoading, note, reloadAfterMutation, updateLoadedSource]);

  const handlePreview = useCallback(async () => {
    if (!detail || detailLoading) return;
    const targetName = detail.name;
    setPreviewing(true);
    setPreviewError(null);
    try {
      const trimmedSlug = slug.trim();
      const result = await previewTemplate(targetName, {
        source: sourceRef.current,
        ...(trimmedSlug ? { slug: trimmedSlug } : {}),
      });
      if (loadedNameRef.current !== targetName) return;
      setPreviewHtml(result.html);
    } catch (err) {
      if (loadedNameRef.current !== targetName) return;
      setPreviewHtml(null);
      setPreviewError(errorMessage(err, 'Error al generar la vista previa'));
    } finally {
      setPreviewing(false);
    }
  }, [detail, detailLoading, slug]);

  const handleRestore = useCallback(
    async (version: TemplateVersion) => {
      if (!detail || detailLoading) return;
      const targetName = detail.name;
      setBusyVersion(version.version);
      setSaveError(null);
      try {
        await restoreTemplateVersion(targetName, version.version);
        void message.success(`Versión ${version.version} restaurada`);
        // La restauración descarta explícitamente los cambios locales (el
        // usuario lo confirmó). Forzamos recarga completa.
        isDirtyRef.current = false;
        sourceRef.current = '';
        loadedSourceRef.current = '';
        await Promise.all([loadDetail(targetName), refreshList()]);
      } catch (err) {
        setSaveError(errorMessage(err, 'Error al restaurar la versión'));
      } finally {
        setBusyVersion(null);
      }
    },
    [detail, detailLoading, loadDetail, refreshList],
  );

  const handleReset = useCallback(async () => {
    if (!detail || detailLoading) return;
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
      await Promise.all([loadDetail(targetName), refreshList()]);
    } catch (err) {
      setSaveError(errorMessage(err, 'Error al restablecer la plantilla'));
    } finally {
      setResetting(false);
    }
  }, [detail, detailLoading, loadDetail, refreshList]);


  const handleCreate = useCallback(async () => {
    const name = newName.trim();
    if (!TEMPLATE_NAME_PATTERN.test(name) || name.length > 80) {
      setNewNameError('Nombre no válido: usa minúsculas, dígitos, guiones o guiones bajos y termina en .html.');
      return;
    }
    setCreating(true);
    setNewNameError(null);
    setCreateError(null);
    try {
      // El POST devuelve una TemplateVersion sin `name`: no dependemos de
      // su cuerpo; usamos el nombre ya validado/enviado en la petición.
      await createTemplate({
        name,
        source: newSource,
      });
      void message.success('Plantilla creada');
      setCreateOpen(false);
      setNewName('');
      setNewSource(STARTER_SOURCE);
      await refreshList();
      // Carga la plantilla creada en el editor (recarga el detalle para
      // tener el source persistido tal cual).
      if (!isDirtyRef.current) {
        await loadDetail(name);
      }
    } catch (err) {
      setCreateError(errorMessage(err, 'Error al crear la plantilla'));
    } finally {
      setCreating(false);
    }
  }, [loadDetail, newName, newSource, refreshList]);

  const handleDelete = useCallback(
    async (name: string) => {
      setDeletingName(name);
      try {
        await deleteTemplate(name);
        setListError(null);
        void message.success('Plantilla borrada');
        if (loadedNameRef.current === name) {
          detailRequestRef.current += 1;
          loadedNameRef.current = null;
          sourceRef.current = '';
          loadedSourceRef.current = '';
          isDirtyRef.current = false;
          setDetail(null);
          setSource('');
          setLoadedSource('');
          setVersions([]);
          setPreviewHtml(null);
          setPreviewError(null);
          setSaveError(null);
          setDetailError(null);
        }
        await refreshList();
      } catch (err) {
        setListError(errorMessage(err, 'Error al borrar la plantilla'));
      } finally {
        setDeletingName(null);
      }
    },
    [refreshList],
  );

  const columns: ColumnsType<TemplateSummary> = useMemo(
    () => [
      { title: 'Nombre', dataIndex: 'name', key: 'name' },
      {
        title: 'Estado',
        key: 'status',
        render: (_value: unknown, record: TemplateSummary) => (
          <Space size="small" wrap>
            {record.is_custom ? <Tag color="purple">Ad-hoc</Tag> : <Tag>Default</Tag>}
            {record.modified ? (
              <Tag color="blue">Modificada</Tag>
            ) : record.is_custom ? null : (
              <Tag>Original</Tag>
            )}
          </Space>
        ),
      },
      {
        title: 'Versión',
        dataIndex: 'version',
        key: 'version',
        render: (value: number | null) => formatVersion(value),
      },
      {
        title: 'Actualizada',
        dataIndex: 'updated_at',
        key: 'updated_at',
        render: (value: string | null) => formatDate(value),
      },
      {
        title: 'Acciones',
        key: 'actions',
        render: (_value: unknown, record: TemplateSummary) => (
          <Space size="small" wrap>
            <Button
              size="small"
              aria-label={`Editar ${record.name}`}
              onClick={() => requestSelectTemplate(record.name)}
            >
              Editar
            </Button>
            {record.is_default ? (
              <Tooltip title="Plantilla por defecto">
                <span>
                  <Button
                    size="small"
                    danger
                    disabled
                    aria-label={`Borrar ${record.name}`}
                  >
                    Borrar
                  </Button>
                </span>
              </Tooltip>
            ) : (
              <Popconfirm
                title={`¿Borrar ${record.name}?`}
                description="Se eliminará la plantilla. Los contenidos que la usen volverán a la plantilla por defecto."
                okText="Sí, borrar"
                cancelText="Cancelar"
                okButtonProps={{ danger: true, loading: deletingName === record.name }}
                onConfirm={() => handleDelete(record.name)}
              >
                <Button
                  size="small"
                  danger
                  aria-label={`Borrar ${record.name}`}
                  loading={deletingName === record.name}
                >
                  Borrar
                </Button>
              </Popconfirm>
            )}
          </Space>
        ),
      },
    ],
    [handleDelete, requestSelectTemplate, deletingName],
  );

  const slugId = 'template-preview-slug';

  return (
    <div>
      <PageHeader
        title="Plantillas"
        description="Edita las plantillas públicas del sitio. Los cambios se guardan como una nueva versión y el original embebido queda siempre disponible."
        extra={
          <Button
            type="primary"
            icon={<PlusOutlined />}
            aria-label="Nueva"
            onClick={() => {
              setNewName('');
              setNewSource(STARTER_SOURCE);
              setNewNameError(null);
              setCreateError(null);
              setCreateOpen(true);
            }}
          >
            Nueva
          </Button>
        }
      />

      {listError ? (
        <Alert type="error" title={listError} showIcon style={{ marginBottom: token.margin }} />
      ) : null}

      <Table<TemplateSummary>
        rowKey="name"
        loading={listLoading}
        dataSource={items}
        columns={columns}
        pagination={false}
        scroll={{ x: 'max-content' }}
        locale={{
          emptyText: listLoading ? null : <Empty description="No hay plantillas que mostrar" />,
        }}
      />

      {detailError ? (
        <Alert type="error" title={detailError} showIcon style={{ marginTop: token.margin, marginBottom: token.margin }} />
      ) : null}

      {detail ? (
        <div style={{ marginTop: token.marginLG }}>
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
              disabled={detailLoading}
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
              disabled={detailLoading || saving}
              onClick={() => void handleSave()}
            >
              Guardar
            </Button>
            <Button loading={previewing} disabled={detailLoading} onClick={() => void handlePreview()}>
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
                <Button danger loading={resetting} disabled={detailLoading}>
                  Restablecer original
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
                srcDoc={previewHtml}
                style={{
                  width: '100%',
                  minHeight: 320,
                  border: `1px solid ${token.colorBorder}`,
                  borderRadius: token.borderRadius,
                  background: token.colorBgContainer,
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
                        disabled={detailLoading}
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
                disabled={detailLoading}
                style={{ fontFamily: token.fontFamilyCode }}
              />
            </FormField>
          </div>
          ) : null}
        </div>
      ) : null}

      <Modal
        title="Nueva plantilla"
        open={createOpen}
        okText="Crear"
        cancelText="Cancelar"
        confirmLoading={creating}
        onOk={() => void handleCreate()}
        onCancel={() => {
          setCreateOpen(false);
          setNewNameError(null);
          setCreateError(null);
        }}
      >
        <FormField
          label="Nombre"
          htmlFor="new-template-name"
          extra={
            <span style={{ color: token.colorTextSecondary }}>
              Minúsculas, dígitos, guiones o guiones bajos; termina en .html (p. ej. landing.html).
            </span>
          }
        >
          <Input
            id="new-template-name"
            aria-label="Nombre"
            placeholder="landing.html"
            value={newName}
            status={newNameError ? 'error' : undefined}
            onChange={(e) => {
              setNewName(e.target.value);
              if (newNameError) setNewNameError(null);
            }}
          />
        </FormField>
        {newNameError ? (
          <Alert
            type="error"
            title={newNameError}
            showIcon
            role="alert"
            style={{ marginBottom: token.margin }}
          />
        ) : null}
        {createError ? (
          <Alert
            type="error"
            title={createError}
            showIcon
            role="alert"
            style={{ marginBottom: token.margin }}
          />
        ) : null}
        <FormField label="Código fuente inicial" htmlFor="new-template-source">
          <Input.TextArea
            id="new-template-source"
            aria-label="Código fuente inicial"
            value={newSource}
            rows={8}
            style={{ fontFamily: token.fontFamilyCode }}
            onChange={(e) => setNewSource(e.target.value)}
          />
        </FormField>
      </Modal>

      <Modal
        title="Cambios sin guardar"
        open={pendingTemplateName !== null}
        okText="Descartar y cambiar"
        cancelText="Mantener cambios"
        onOk={() => {
          const name = pendingTemplateName;
          setPendingTemplateName(null);
          if (name) void loadDetail(name);
        }}
        onCancel={() => setPendingTemplateName(null)}
      >
        <p>
          Tienes cambios sin guardar
          {detail ? ` en ${detail.name}` : ''}. Si cambias a otra plantilla, se perderán.
        </p>
      </Modal>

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
