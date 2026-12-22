import {
  Alert,
  Button,
  Empty,
  Input,
  Modal,
  Pagination,
  Popconfirm,
  Select,
  Space,
  Table,
  message,
  theme,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { useCallback, useEffect, useMemo, useState } from 'react';
import PageHeader from '../components/PageHeader.tsx';
import FormField from '../components/FormField.tsx';
import { apiGet, apiSend } from '../api/client';
import type { ListRedirectsResponse, NewRedirect, Redirect } from '../types/redirects';

const STATUS_CODE_OPTIONS = [301, 302, 307, 308].map((code) => ({
  value: code,
  label: String(code),
}));

interface FieldErrors {
  from?: string;
  to?: string;
}

const SAME_SITE_PATH_MESSAGE =
  'debe ser un path same-site (p. ej. /ruta-antigua)';

function errorMessage(err: unknown, fallback: string): string {
  const raw = err instanceof Error ? err.message : fallback;
  if (!raw) return fallback;
  try {
    const parsed = JSON.parse(raw) as { error?: unknown };
    if (parsed && typeof parsed.error === 'string' && parsed.error) return parsed.error;
  } catch {
    // no JSON
  }
  return raw;
}

function isUnsafeSameSitePath(value: string): boolean {
  if (!value.startsWith('/')) return true;
  if (value.startsWith('//')) return true;
  if (value.startsWith('/\\')) return true;
  // CR/LF (raw o codificados) y authority injection codificada en posición inicial.
  if (/[\r\n]/.test(value)) return true;
  const lower = value.toLowerCase();
  if (lower.startsWith('/%2f') || lower.startsWith('/%5c')) return true;
  if (lower.includes('%0d') || lower.includes('%0a')) return true;
  return false;
}

function normalizePathForCompare(value: string): string {
  const trimmed = value.trim();
  const withoutTrailing = trimmed.length > 1 ? trimmed.replace(/\/+$/, '') : trimmed;
  return withoutTrailing.toLowerCase();
}

function validatePaths(fromPath: string, toPath: string): FieldErrors {
  const errors: FieldErrors = {};
  const from = fromPath.trim();
  const to = toPath.trim();
  if (!from) {
    errors.from = 'El origen es obligatorio y debe empezar por /';
  } else if (isUnsafeSameSitePath(from)) {
    errors.from = `El origen ${SAME_SITE_PATH_MESSAGE}`;
  }
  if (!to) {
    errors.to = 'El destino es obligatorio y debe empezar por /';
  } else if (isUnsafeSameSitePath(to)) {
    errors.to = `El destino ${SAME_SITE_PATH_MESSAGE}`;
  }
  if (!errors.from && !errors.to && normalizePathForCompare(from) === normalizePathForCompare(to)) {
    errors.to = 'El destino no puede resolver al mismo path que el origen';
  }
  return errors;
}

export interface RedirectsProps {
  /** Página inicial (1-based) para pruebas/integración. */
  initialPage?: number;
  pageSize?: number;
}

export default function Redirects(props: RedirectsProps) {
  const { token } = theme.useToken();
  const pageSize = props.pageSize ?? 10;
  const [items, setItems] = useState<Redirect[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [pagination, setPagination] = useState({
    limit: pageSize,
    offset: Math.max(0, (props.initialPage ?? 1) - 1) * pageSize,
  });
  const [total, setTotal] = useState(0);
  const [reloadKey, setReloadKey] = useState(0);

  const [modalOpen, setModalOpen] = useState(false);
  const [editing, setEditing] = useState<Redirect | null>(null);
  const [fromPath, setFromPath] = useState('');
  const [toPath, setToPath] = useState('');
  const [statusCode, setStatusCode] = useState(301);
  const [saving, setSaving] = useState(false);
  const [modalError, setModalError] = useState<string | null>(null);
  const [fieldErrors, setFieldErrors] = useState<FieldErrors>({});

  useEffect(() => {
    let cancelled = false;
    const controller = new AbortController();

    async function fetchRedirects() {
      setLoading(true);
      setError(null);
      const params = new URLSearchParams();
      params.set('limit', String(pagination.limit));
      params.set('offset', String(pagination.offset));
      try {
        const data = await apiGet<ListRedirectsResponse>(
          `/api/admin/redirects?${params.toString()}`,
          { signal: controller.signal },
        );
        if (cancelled) return;
        const list = data.items ?? [];
        setItems(list);
        setTotal(data.total ?? list.length);
        setPagination((prev) => ({
          limit: data.limit ?? prev.limit,
          offset: data.offset ?? prev.offset,
        }));
      } catch (err) {
        if (cancelled) return;
        if (err instanceof DOMException && err.name === 'AbortError') return;
        setError(errorMessage(err, 'Error al cargar las redirecciones'));
      } finally {
        if (!cancelled) setLoading(false);
      }
    }

    void fetchRedirects();
    return () => {
      cancelled = true;
      controller.abort();
    };
  }, [pagination.limit, pagination.offset, reloadKey]);

  const refresh = useCallback(() => setReloadKey((k) => k + 1), []);

  const refreshFirstPage = useCallback(() => {
    setPagination((prev) => (prev.offset === 0 ? prev : { ...prev, offset: 0 }));
    setReloadKey((k) => k + 1);
  }, []);

  const handlePageChange = useCallback(
    (page: number, nextPageSize?: number) => {
      const size = nextPageSize ?? pagination.limit;
      setPagination({ limit: size, offset: (page - 1) * size });
    },
    [pagination.limit],
  );

  const currentPage =
    pagination.limit > 0 ? Math.floor(pagination.offset / pagination.limit) + 1 : 1;

  const openCreate = useCallback(() => {
    setEditing(null);
    setFromPath('');
    setToPath('');
    setStatusCode(301);
    setModalError(null);
    setFieldErrors({});
    setModalOpen(true);
  }, []);

  const openEdit = useCallback((record: Redirect) => {
    setEditing(record);
    setFromPath(record.from_path);
    setToPath(record.to_path);
    setStatusCode(record.status_code);
    setModalError(null);
    setFieldErrors({});
    setModalOpen(true);
  }, []);

  const closeModal = useCallback(() => {
    setModalOpen(false);
  }, []);

  const handleSave = useCallback(async () => {
    const errors = validatePaths(fromPath, toPath);
    setFieldErrors(errors);
    if (errors.from || errors.to) return;

    const payload: NewRedirect = {
      from_path: fromPath.trim(),
      to_path: toPath.trim(),
      status_code: statusCode,
    };

    setSaving(true);
    setModalError(null);
    try {
      if (editing) {
        await apiSend<Redirect>(`/api/admin/redirects/${encodeURIComponent(editing.id)}`, {
          method: 'PUT',
          body: JSON.stringify(payload),
        });
        void message.success('Redirección actualizada');
        setModalOpen(false);
        refresh();
      } else {
        await apiSend<Redirect>('/api/admin/redirects', {
          method: 'POST',
          body: JSON.stringify(payload),
        });
        void message.success('Redirección creada');
        setModalOpen(false);
        refreshFirstPage();
      }
    } catch (err) {
      setModalError(errorMessage(err, 'Error al guardar la redirección'));
    } finally {
      setSaving(false);
    }
  }, [editing, fromPath, refresh, refreshFirstPage, statusCode, toPath]);

  const handleDelete = useCallback(
    async (record: Redirect) => {
      try {
        await apiSend<{ ok: boolean }>(
          `/api/admin/redirects/${encodeURIComponent(record.id)}`,
          { method: 'DELETE' },
        );
        void message.success('Redirección borrada');
        if (items.length === 1 && pagination.offset > 0) {
          setPagination((prev) => ({
            limit: prev.limit,
            offset: Math.max(0, prev.offset - prev.limit),
          }));
        } else {
          refresh();
        }
      } catch (err) {
        void message.error(errorMessage(err, 'Error al borrar la redirección'));
      }
    },
    [items.length, pagination.offset, refresh],
  );

  const columns: ColumnsType<Redirect> = useMemo(
    () => [
      { title: 'Origen', dataIndex: 'from_path', key: 'from_path' },
      { title: 'Destino', dataIndex: 'to_path', key: 'to_path' },
      { title: 'Código', dataIndex: 'status_code', key: 'status_code' },
      { title: 'Creado', dataIndex: 'created_at', key: 'created_at' },
      { title: 'Hits', dataIndex: 'hits', key: 'hits', width: 90 },
      {
        title: 'Acciones',
        key: 'actions',
        render: (_value: unknown, record: Redirect) => (
          <Space size="small">
            <Button
              size="small"
              aria-label={`Editar ${record.from_path}`}
              onClick={() => openEdit(record)}
            >
              Editar
            </Button>
            <Popconfirm
              title="¿Borrar esta redirección?"
              description={`${record.from_path} dejará de redirigir a ${record.to_path}.`}
              okText="Borrar"
              cancelText="Cancelar"
              okButtonProps={{ danger: true }}
              onConfirm={() => handleDelete(record)}
            >
              <Button
                size="small"
                danger
                aria-label={`Borrar ${record.from_path}`}
              >
                Borrar
              </Button>
            </Popconfirm>
          </Space>
        ),
      },
    ],
    [handleDelete, openEdit],
  );

  return (
    <div>
      <PageHeader
        title="Redirecciones"
        description="Gestiona las redirecciones permanentes y temporales del sitio."
        extra={
          <Button type="primary" onClick={openCreate}>
            Nueva redirección
          </Button>
        }
      />

      {error ? (
        <Alert type="error" title={error} showIcon style={{ marginBottom: token.margin }} />
      ) : null}

      <Table<Redirect>
        rowKey="id"
        loading={loading}
        dataSource={items}
        columns={columns}
        pagination={false}
        scroll={{ x: 'max-content' }}
        locale={{
          emptyText: loading ? null : <Empty description="No hay redirecciones que mostrar" />,
        }}
      />

      <Pagination
        current={currentPage}
        pageSize={pagination.limit}
        total={total}
        onChange={handlePageChange}
        showQuickJumper
        showSizeChanger
        style={{ marginTop: token.marginLG }}
      />

      <Modal
        title={editing ? 'Editar redirección' : 'Nueva redirección'}
        open={modalOpen}
        onOk={() => void handleSave()}
        onCancel={closeModal}
        okText={editing ? 'Guardar' : 'Crear'}
        cancelText="Cancelar"
        confirmLoading={saving}
        destroyOnHidden
      >
        {modalError ? (
          <Alert type="error" title={modalError} showIcon style={{ marginBottom: token.margin }} />
        ) : null}
        <div>
          <FormField
            label="Origen"
            htmlFor="redirect-from"
            required
            extra={
              fieldErrors.from ? (
                <div id="redirect-from-error" style={{ color: token.colorError }}>
                  {fieldErrors.from}
                </div>
              ) : null
            }
          >
            <Input
              id="redirect-from"
              aria-label="Origen"
              placeholder="/ruta-antigua"
              value={fromPath}
              status={fieldErrors.from ? 'error' : undefined}
              aria-invalid={fieldErrors.from ? true : undefined}
              aria-describedby={fieldErrors.from ? 'redirect-from-error' : undefined}
              onChange={(e) => setFromPath(e.target.value)}
            />
          </FormField>
          <FormField
            label="Destino"
            htmlFor="redirect-to"
            required
            extra={
              fieldErrors.to ? (
                <div id="redirect-to-error" style={{ color: token.colorError }}>
                  {fieldErrors.to}
                </div>
              ) : null
            }
          >
            <Input
              id="redirect-to"
              aria-label="Destino"
              placeholder="/ruta-nueva"
              value={toPath}
              status={fieldErrors.to ? 'error' : undefined}
              aria-invalid={fieldErrors.to ? true : undefined}
              aria-describedby={fieldErrors.to ? 'redirect-to-error' : undefined}
              onChange={(e) => setToPath(e.target.value)}
            />
          </FormField>
          <FormField label="Código" htmlFor="redirect-status">
            <Select<number>
              id="redirect-status"
              aria-label="Código"
              style={{ width: '100%' }}
              value={statusCode}
              options={STATUS_CODE_OPTIONS}
              onChange={(value) => setStatusCode(value)}
            />
          </FormField>
        </div>
      </Modal>
    </div>
  );
}
