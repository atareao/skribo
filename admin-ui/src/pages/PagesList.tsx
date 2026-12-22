import { useCallback, useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Alert,
  Button,
  Pagination,
  Popconfirm,
  Select,
  Space,
  Table,
  Tag,
  Typography,
  message,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import PageHeader from '../components/PageHeader.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { usePages, useDeletePage } from '../hooks/usePages';
import type { Page, PageStatus } from '../types/content';

const { Text } = Typography;

const STATUS_FILTER_OPTIONS: { value: string; label: string }[] = [
  { value: '', label: 'Todos los estados' },
  { value: 'draft', label: 'Borrador' },
  { value: 'published', label: 'Publicado' },
  { value: 'archived', label: 'Archivado' },
];

const STATUS_META: Record<PageStatus, { color: string; label: string }> = {
  draft: { color: 'default', label: 'Borrador' },
  published: { color: 'green', label: 'Publicado' },
  archived: { color: 'orange', label: 'Archivado' },
};

export function PagesList() {
  const navigate = useNavigate();
  const isMobile = useIsMobile();

  const [statusFilter, setStatusFilter] = useState<string>('');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(10);

  const offset = (page - 1) * pageSize;
  const { data, isLoading, error } = usePages({
    limit: pageSize,
    offset,
    status: statusFilter || undefined,
  });
  const deletePage = useDeletePage();

  const items = data?.items ?? [];
  const total = data?.total ?? 0;

  // Si la página actual queda vacía tras borrar, retroceder.
  useEffect(() => {
    if (!isLoading && items.length === 0 && page > 1 && total > 0) {
      setPage((p) => Math.max(1, p - 1));
    }
  }, [isLoading, items.length, page, total]);

  const openEdit = useCallback(
    (record: Page) => {
      navigate(`/admin/pages/${record.id}`);
    },
    [navigate],
  );

  const handleDelete = useCallback(
    async (record: Page) => {
      try {
        await deletePage.mutateAsync(String(record.id));
        message.success('Página eliminada');
      } catch (err) {
        message.error(err instanceof Error ? err.message : 'Error al borrar la página');
      }
    },
    [deletePage],
  );

  const columns: ColumnsType<Page> = useMemo(
    () => [
      {
        title: 'Título',
        dataIndex: 'title',
        key: 'title',
        render: (title: string, record: Page) => (
          <Button
            type="link"
            style={{ padding: 0, height: 'auto' }}
            onClick={() => navigate(`/admin/pages/${record.id}`)}
          >
            {title}
          </Button>
        ),
      },
      {
        title: 'Slug',
        dataIndex: 'slug',
        key: 'slug',
        render: (slug: string) => <Text code>{slug}</Text>,
      },
      {
        title: 'Estado',
        dataIndex: 'status',
        key: 'status',
        width: 120,
        render: (status: PageStatus) => {
          const meta = STATUS_META[status] ?? { color: 'default', label: status };
          return <Tag color={meta.color}>{meta.label}</Tag>;
        },
      },
      {
        title: 'Acciones',
        key: 'actions',
        width: 180,
        render: (_: unknown, record: Page) => (
          <Space size="small" wrap>
            <Button
              size="small"
              aria-label={`Editar ${record.title}`}
              onClick={() => openEdit(record)}
            >
              Editar
            </Button>
            <Popconfirm
              title="¿Borrar esta página?"
              description="Esta acción no se puede deshacer."
              okText="Borrar"
              cancelText="Cancelar"
              okButtonProps={{ danger: true }}
              onConfirm={() => void handleDelete(record)}
            >
              <Button
                size="small"
                danger
                aria-label={`Borrar ${record.title}`}
                loading={deletePage.isPending && String(deletePage.variables) === String(record.id)}
              >
                Borrar
              </Button>
            </Popconfirm>
          </Space>
        ),
      },
    ],
    [navigate, openEdit, handleDelete, deletePage.isPending, deletePage.variables],
  );

  return (
    <div>
      <PageHeader
        title="Páginas"
        description="Gestiona las páginas estáticas del sitio."
        extra={
          <Button type="primary" onClick={() => navigate('/admin/pages/new')}>
            Nueva página
          </Button>
        }
      />

      {error ? (
        <Alert
          type="error"
          showIcon
          style={{ marginBottom: 16 }}
          message="Error al cargar páginas"
          description={error instanceof Error ? error.message : String(error)}
        />
      ) : null}

      <Space wrap style={{ marginBottom: 16 }}>
        <Select
          aria-label="Filtrar por estado"
          style={{ width: isMobile ? '100%' : 200 }}
          value={statusFilter}
          options={STATUS_FILTER_OPTIONS}
          onChange={(v: string) => {
            setStatusFilter(v);
            setPage(1);
          }}
        />
      </Space>

      <div style={{ width: '100%', overflowX: isMobile ? 'auto' : undefined }}>
        <Table<Page>
          rowKey="id"
          loading={isLoading}
          dataSource={items}
          columns={columns}
          pagination={false}
          scroll={{ x: 'max-content' }}
          locale={{ emptyText: isLoading ? ' ' : 'No hay páginas que mostrar' }}
        />
      </div>

      {total > 0 ? (
        <div
          style={{
            marginTop: 16,
            display: 'flex',
            justifyContent: isMobile ? 'center' : 'flex-end',
          }}
        >
          <Pagination
            current={page}
            pageSize={pageSize}
            total={total}
            showSizeChanger={!isMobile}
            size={isMobile ? 'small' : undefined}
            onChange={(p: number, ps: number) => {
              setPage(p);
              setPageSize(ps);
            }}
          />
        </div>
      ) : null}
    </div>
  );
}
