import { useCallback, useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Alert,
  Button,
  Empty,
  Pagination,
  Popconfirm,
  Space,
  Table,
  Tag,
  Typography,
  message,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import PageHeader from '../components/PageHeader.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { useRedirects, useDeleteRedirect } from '../hooks/useRedirects';
import type { Redirect } from '../types/redirects';

const { Text } = Typography;

const CODE_COLORS: Record<number, string> = {
  301: 'green',
  302: 'blue',
  307: 'orange',
  308: 'purple',
};

export function RedirectsList() {
  const navigate = useNavigate();
  const isMobile = useIsMobile();

  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(10);

  const offset = (page - 1) * pageSize;
  const { data, isLoading, error } = useRedirects({ limit: pageSize, offset });
  const deleteRedirect = useDeleteRedirect();

  const items = data?.items ?? [];
  const total = data?.total ?? 0;

  // Si la página actual queda vacía tras borrar, retroceder.
  useEffect(() => {
    if (!isLoading && items.length === 0 && page > 1 && total > 0) {
      setPage((p) => Math.max(1, p - 1));
    }
  }, [isLoading, items.length, page, total]);

  const openEdit = useCallback(
    (record: Redirect) => {
      navigate(`/admin/redirects/${encodeURIComponent(record.id)}`);
    },
    [navigate],
  );

  const handleDelete = useCallback(
    async (record: Redirect) => {
      try {
        await deleteRedirect.mutateAsync(String(record.id));
        message.success('Redirección eliminada');
      } catch (err) {
        message.error(err instanceof Error ? err.message : 'Error al borrar la redirección');
      }
    },
    [deleteRedirect],
  );

  const columns: ColumnsType<Redirect> = useMemo(
    () => [
      {
        title: 'Origen',
        dataIndex: 'from_path',
        key: 'from_path',
        render: (fromPath: string, record: Redirect) => (
          <Button
            type="link"
            style={{ padding: 0, height: 'auto' }}
            onClick={() => navigate(`/admin/redirects/${encodeURIComponent(record.id)}`)}
          >
            {fromPath}
          </Button>
        ),
      },
      {
        title: 'Patrón',
        dataIndex: 'pattern',
        key: 'pattern',
        render: (pattern: string | null | undefined) =>
          pattern ? <Text code>{pattern}</Text> : <Text type="secondary">—</Text>,
      },
      {
        title: 'Destino',
        dataIndex: 'to_path',
        key: 'to_path',
        render: (toPath: string) => <Text code>{toPath}</Text>,
      },
      {
        title: 'Código',
        dataIndex: 'status_code',
        key: 'status_code',
        width: 100,
        render: (code: number) => (
          <Tag color={CODE_COLORS[code] ?? 'default'}>{code}</Tag>
        ),
      },
      {
        title: 'Hits',
        dataIndex: 'hits',
        key: 'hits',
        width: 90,
        render: (hits: number) => <Text>{hits}</Text>,
      },
      {
        title: 'Acciones',
        key: 'actions',
        width: 180,
        render: (_: unknown, record: Redirect) => (
          <Space size="small" wrap>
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
              onConfirm={() => void handleDelete(record)}
            >
              <Button
                size="small"
                danger
                aria-label={`Borrar ${record.from_path}`}
                loading={
                  deleteRedirect.isPending &&
                  String(deleteRedirect.variables) === String(record.id)
                }
              >
                Borrar
              </Button>
            </Popconfirm>
          </Space>
        ),
      },
    ],
    [navigate, openEdit, handleDelete, deleteRedirect.isPending, deleteRedirect.variables],
  );

  return (
    <div>
      <PageHeader
        title="Redirecciones"
        description="Gestiona las redirecciones permanentes y temporales del sitio."
        extra={
          <Button type="primary" onClick={() => navigate('/admin/redirects/new')}>
            Nueva redirección
          </Button>
        }
      />

      {error ? (
        <Alert
          type="error"
          showIcon
          style={{ marginBottom: 16 }}
          message="Error al cargar redirecciones"
          description={error instanceof Error ? error.message : String(error)}
        />
      ) : null}

      <div style={{ width: '100%', overflowX: isMobile ? 'auto' : undefined }}>
        <Table<Redirect>
          rowKey="id"
          loading={isLoading}
          dataSource={items}
          columns={columns}
          pagination={false}
          scroll={{ x: 'max-content' }}
          locale={{
            emptyText: isLoading ? null : <Empty description="No hay redirecciones que mostrar" />,
          }}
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

export default RedirectsList;
