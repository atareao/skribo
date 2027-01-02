import { useCallback, useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Alert,
  Button,
  Input,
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

/** URL pública de una página; en dev Vite apunta al backend (patrón SeriesList). */
function publicPageUrl(slug: string): string {
  const path = `/${slug}/`;
  return import.meta.env.DEV ? `http://127.0.0.1:8080${path}` : path;
}

/** Fecha de la página en es-ES (dd/mm/aaaa); `—` si no hay. */
function formatPageDate(value?: string | null): string {
  if (!value) return '—';
  const d = new Date(value);
  if (Number.isNaN(d.getTime())) return value;
  return d.toLocaleDateString('es-ES', { year: 'numeric', month: '2-digit', day: '2-digit' });
}

export function PagesList() {
  const navigate = useNavigate();
  const isMobile = useIsMobile();

  const [statusFilter, setStatusFilter] = useState<string>('');
  const [titleQ, setTitleQ] = useState<string>('');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(10);

  const offset = (page - 1) * pageSize;
  const { data, isLoading, error } = usePages({
    limit: pageSize,
    offset,
    status: statusFilter || undefined,
    q: titleQ || undefined,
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
        title: 'Fecha',
        dataIndex: 'updated_at',
        key: 'updated_at',
        width: 130,
        render: (value: string | null | undefined) => formatPageDate(value),
      },
      {
        title: 'Acciones',
        key: 'actions',
        width: 250,
        render: (_: unknown, record: Page) => (
          <Space size="small" wrap>
            <Button
              size="small"
              aria-label={`Editar ${record.title}`}
              onClick={() => openEdit(record)}
            >
              Editar
            </Button>
            {record.status === 'published' ? (
              <Button
                size="small"
                href={publicPageUrl(record.slug)}
                target="_blank"
                rel="noreferrer"
                aria-label={`Mostrar ${record.title}`}
              >
                Mostrar
              </Button>
            ) : null}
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
      <PageHeader title="Páginas" />

      {error ? (
        <Alert
          type="error"
          showIcon
          style={{ marginBottom: 16 }}
          message="Error al cargar páginas"
          description={error instanceof Error ? error.message : String(error)}
        />
      ) : null}

      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, marginBottom: 16, alignItems: 'center' }}>
        <Input.Search
          placeholder="Filtrar por título"
          aria-label="Filtrar por título"
          allowClear
          style={{ width: isMobile ? '100%' : 220 }}
          onSearch={(value: string) => {
            setTitleQ(value.trim());
            setPage(1);
          }}
        />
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
        <Button
          type="primary"
          onClick={() => navigate('/admin/pages/new')}
          style={isMobile ? { width: '100%' } : { marginLeft: 'auto' }}
        >
          Nueva página
        </Button>
      </div>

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