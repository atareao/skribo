import { Alert, Button, Empty, Pagination, Popconfirm, Space, Table, Tag, Tooltip, message, theme } from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { PlusOutlined } from '@ant-design/icons';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import PageHeader from '../components/PageHeader.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { activateCssTheme, deleteCssTheme, listCssThemes } from '../api/cssThemes';
import type { CssThemeSummary } from '../types/cssThemes';
import { errorMessage, formatDate, formatVersion } from './template-helpers.ts';

export default function CssThemesList() {
  const { token } = theme.useToken();
  const navigate = useNavigate();
  const isMobile = useIsMobile();
  const [items, setItems] = useState<CssThemeSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [deletingName, setDeletingName] = useState<string | null>(null);
  const [activatingName, setActivatingName] = useState<string | null>(null);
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
        const data = await listCssThemes(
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
        setError(errorMessage(err, 'Error al cargar los temas CSS'));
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
        await deleteCssTheme(name);
        setError(null);
        void message.success('Tema CSS borrado');
        // Patrón TemplatesList: si era el último elemento de una página >1,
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
        setError(errorMessage(err, 'Error al borrar el tema CSS'));
      } finally {
        setDeletingName(null);
      }
    },
    [items.length, pagination.offset],
  );

  const handleActivate = useCallback(
    async (name: string) => {
      setActivatingName(name);
      try {
        await activateCssTheme(name);
        setError(null);
        void message.success('Tema CSS activado');
        setReloadKey((k) => k + 1);
      } catch (err) {
        setError(errorMessage(err, 'Error al activar el tema CSS'));
      } finally {
        setActivatingName(null);
      }
    },
    [],
  );

  const columns: ColumnsType<CssThemeSummary> = useMemo(
    () => [
      { title: 'Nombre', dataIndex: 'name', key: 'name' },
      {
        title: 'Descripción',
        dataIndex: 'description',
        key: 'description',
        render: (value: string | null) => value ?? '—',
      },
      {
        title: 'Versión',
        dataIndex: 'version',
        key: 'version',
        render: (value: number | null) => formatVersion(value),
      },
      {
        title: 'Estado',
        key: 'status',
        render: (_value: unknown, record: CssThemeSummary) => (
          <Space size="small" wrap>
            {record.is_active ? (
              <Tag color="green">Activo</Tag>
            ) : (
              <Tag>Inactivo</Tag>
            )}
            {record.is_embedded ? <Tag color="blue">Embebido</Tag> : null}
          </Space>
        ),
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
        render: (_value: unknown, record: CssThemeSummary) => (
          <Space size="small" wrap>
            <Button
              size="small"
              aria-label={`Editar ${record.name}`}
              onClick={() => navigate(`/admin/css-themes/${encodeURIComponent(record.name)}`)}
            >
              Editar
            </Button>
            {record.is_active ? (
              <Tooltip title="Ya está activo">
                <span>
                  <Button size="small" disabled aria-label={`Activar ${record.name}`}>
                    Activar
                  </Button>
                </span>
              </Tooltip>
            ) : (
              <Button
                size="small"
                aria-label={`Activar ${record.name}`}
                loading={activatingName === record.name}
                disabled={activatingName !== null || deletingName !== null}
                onClick={() => void handleActivate(record.name)}
              >
                Activar
              </Button>
            )}
            {record.is_embedded ? (
              <Tooltip title="Tema embebido: no se puede borrar">
                <span>
                  <Button size="small" danger disabled aria-label={`Borrar ${record.name}`}>
                    Borrar
                  </Button>
                </span>
              </Tooltip>
            ) : (
              <Popconfirm
                title={`¿Borrar ${record.name}?`}
                description="Se eliminará el tema CSS. Se conservará el historial pero el tema dejará de estar disponible."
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
                  disabled={activatingName !== null}
                >
                  Borrar
                </Button>
              </Popconfirm>
            )}
          </Space>
        ),
      },
    ],
    [activatingName, deletingName, handleActivate, handleDelete, navigate],
  );

  return (
    <div>
      <PageHeader
        title="Temas CSS"
        description="Gestiona los temas CSS del blog: crea, edita, previsualiza y activa el CSS que se sirve públicamente."
        extra={
          <Button
            type="primary"
            icon={<PlusOutlined />}
            aria-label="Nuevo tema CSS"
            onClick={() => navigate('/admin/css-themes/new')}
          >
            Nuevo
          </Button>
        }
      />

      {error ? (
        <Alert type="error" title={error} showIcon style={{ marginBottom: token.margin }} />
      ) : null}

      <Table<CssThemeSummary>
        rowKey="name"
        loading={loading}
        dataSource={items}
        columns={columns}
        pagination={false}
        scroll={{ x: 'max-content' }}
        locale={{
          emptyText: loading ? null : <Empty description="No hay temas CSS que mostrar" />,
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