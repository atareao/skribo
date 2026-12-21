import { Alert, Button, Empty, Pagination, Popconfirm, Space, Table, Tag, Tooltip, message, theme } from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { PlusOutlined } from '@ant-design/icons';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import PageHeader from '../components/PageHeader.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { deleteTemplate, listTemplates } from '../api/templates';
import type { TemplateSummary } from '../types/templates';
import { errorMessage, formatDate, formatVersion } from './template-helpers.ts';

export default function TemplatesList() {
  const { token } = theme.useToken();
  const navigate = useNavigate();
  const isMobile = useIsMobile();
  const [items, setItems] = useState<TemplateSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [deletingName, setDeletingName] = useState<string | null>(null);
  const [pagination, setPagination] = useState({ limit: 10, offset: 0 });
  const [total, setTotal] = useState(0);
  const [reloadKey, setReloadKey] = useState(0);

  useEffect(() => {
    let cancelled = false;
    const controller = new AbortController();

    async function fetchList() {
      setLoading(true);
      setError(null);
      try {
        const data = await listTemplates(
          { limit: pagination.limit, offset: pagination.offset },
          { signal: controller.signal },
        );
        if (cancelled) return;
        setItems(data.items);
        setTotal(data.total);
        setPagination({ limit: data.limit, offset: data.offset });
      } catch (err) {
        if (cancelled) return;
        if (err instanceof DOMException && err.name === 'AbortError') return;
        setError(errorMessage(err, 'Error al cargar las plantillas'));
      } finally {
        if (!cancelled) setLoading(false);
      }
    }

    void fetchList();
    return () => {
      cancelled = true;
      controller.abort();
    };
  }, [pagination.limit, pagination.offset, reloadKey]);

  const handlePageChange = (page: number, pageSize?: number) => {
    const size = pageSize ?? pagination.limit;
    setPagination({ limit: size, offset: (page - 1) * size });
  };

  const currentPage = pagination.limit > 0 ? Math.floor(pagination.offset / pagination.limit) + 1 : 1;

  const handleDelete = useCallback(
    async (name: string) => {
      setDeletingName(name);
      try {
        await deleteTemplate(name);
        setError(null);
        void message.success('Plantilla borrada');
        // Patrón Posts: si era el último elemento de una página >1,
        // retroceder de página ya recarga la lista; en el resto, bump de reloadKey.
        if (items.length === 1 && pagination.offset > 0) {
          setPagination((prev) => ({
            limit: prev.limit,
            offset: Math.max(0, prev.offset - prev.limit),
          }));
        } else {
          setReloadKey((k) => k + 1);
        }
      } catch (err) {
        setError(errorMessage(err, 'Error al borrar la plantilla'));
      } finally {
        setDeletingName(null);
      }
    },
    [items.length, pagination.offset],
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
              onClick={() => navigate(`/admin/templates/${encodeURIComponent(record.name)}`)}
            >
              Editar
            </Button>
            {record.is_default ? (
              <Tooltip title="Plantilla por defecto">
                <span>
                  <Button size="small" danger disabled aria-label={`Borrar ${record.name}`}>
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
    [deletingName, handleDelete, navigate],
  );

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
            onClick={() => navigate('/admin/templates/new')}
          >
            Nueva
          </Button>
        }
      />

      {error ? (
        <Alert type="error" title={error} showIcon style={{ marginBottom: token.margin }} />
      ) : null}

      <Table<TemplateSummary>
        rowKey="name"
        loading={loading}
        dataSource={items}
        columns={columns}
        pagination={false}
        scroll={{ x: 'max-content' }}
        locale={{
          emptyText: loading ? null : <Empty description="No hay plantillas que mostrar" />,
        }}
      />

      <Pagination
        current={currentPage}
        pageSize={pagination.limit}
        total={total}
        onChange={handlePageChange}
        showQuickJumper={!isMobile}
        showSizeChanger={!isMobile}
        size={isMobile ? 'small' : undefined}
        style={{ marginTop: token.marginLG }}
      />
    </div>
  );
}
