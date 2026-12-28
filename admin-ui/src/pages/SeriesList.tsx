import { useCallback, useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Alert,
  Button,
  Drawer,
  Form,
  Input,
  Modal,
  Popconfirm,
  Select,
  Space,
  Table,
  Tag,
  Typography,
  message,
  Pagination,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import PageHeader from '../components/PageHeader.tsx';
import SeriesTypeSelector from '../components/SeriesTypeSelector';
import type { SeriesKind } from '../components/SeriesTypeSelector';
import FormField from '../components/FormField.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { useSeries, useCreateSeries, useArchiveSeries } from '../hooks/useSeries';
import type { NewSeriesPayload, Series, SeriesStatus, SeriesType } from '../types/content';
import {
  SERIES_STATUS_COLORS,
  SERIES_STATUS_FILTER_OPTIONS,
  SERIES_STATUS_LABELS,
  SERIES_TYPE_FILTER_OPTIONS,
  SERIES_TYPE_LABELS,
} from '../utils/series-labels.ts';
import { listTemplates } from '../api/templates.ts';
import type { TemplateSummary } from '../types/templates.ts';

function SeriesTypeField(props: { value?: SeriesKind; onChange?: (type: SeriesKind) => void }) {
  return <SeriesTypeSelector value={props.value ?? 'post'} onChange={props.onChange ?? (() => undefined)} />;
}

const { Text } = Typography;
const { TextArea } = Input;

/** URL pública de una serie; en dev Vite apunta al backend (mismo patrón que Posts legacy). */
function publicSeriesUrl(slug: string): string {
  const path = `/${slug}/`;
  return import.meta.env.DEV ? `http://127.0.0.1:8080${path}` : path;
}

/** Fecha del último episodio en es-ES (dd/mm/aaaa); `—` si no hay. */
function formatEpisodeDate(value?: string | null): string {
  if (!value) return '—';
  const d = new Date(value);
  if (Number.isNaN(d.getTime())) return value;
  return d.toLocaleDateString('es-ES', { year: 'numeric', month: '2-digit', day: '2-digit' });
}

interface SeriesFormValues {
  slug: string;
  type: SeriesKind;
  title: string;
  description?: string;
  status: SeriesStatus;
  template: string;
  episode_template: string | null;
}

function toPayload(values: SeriesFormValues): NewSeriesPayload {
  return {
    slug: values.slug.trim(),
    type: values.type,
    title: values.title.trim(),
    description: values.description?.trim() || null,
    status: values.status,
    template: values.template ?? 'series.html',
    episode_template: values.episode_template ?? null,
  };
}

export function SeriesList() {
  const navigate = useNavigate();
  const isMobile = useIsMobile();

  const [typeFilter, setTypeFilter] = useState<string>('');
  const [statusFilter, setStatusFilter] = useState<string>('');
  const [titleQ, setTitleQ] = useState<string>('');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(10);

  const [formOpen, setFormOpen] = useState(false);
  const [form] = Form.useForm<SeriesFormValues>();

  // Plantillas disponibles para los selects de plantilla.
  const [templates, setTemplates] = useState<TemplateSummary[]>([]);
  const [templatesLoading, setTemplatesLoading] = useState(false);
  const [templatesError, setTemplatesError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    async function loadTemplates() {
      setTemplatesLoading(true);
      setTemplatesError(null);
      try {
        // Sin limit el backend aplica su default (20) y el selector
        // quedaría truncado si hubiera más plantillas: pedir un límite
        // amplio explícito para ofrecerlas todas.
        const { items } = await listTemplates({ limit: 200 });
        if (!cancelled) setTemplates(items);
      } catch {
        if (!cancelled) setTemplatesError('No se pudieron cargar las plantillas');
      } finally {
        if (!cancelled) setTemplatesLoading(false);
      }
    }
    void loadTemplates();
    return () => {
      cancelled = true;
    };
  }, []);

  const offset = (page - 1) * pageSize;
  const { data, isLoading, error } = useSeries({
    limit: pageSize,
    offset,
    type: typeFilter || undefined,
    status: statusFilter || undefined,
    q: titleQ || undefined,
  });

  const createSeries = useCreateSeries();
  const archiveSeries = useArchiveSeries();

  const items = data?.items ?? [];
  const total = data?.total ?? 0;

  // Si la página actual queda vacía tras borrar, retroceder.
  useEffect(() => {
    if (!isLoading && items.length === 0 && page > 1 && total > 0) {
      setPage((p) => Math.max(1, p - 1));
    }
  }, [isLoading, items.length, page, total]);

  const openCreate = useCallback(() => {
    form.setFieldsValue({
      slug: '',
      type: 'post',
      title: '',
      description: '',
      status: 'draft',
      template: 'series.html',
      episode_template: null,
    });
    setFormOpen(true);
  }, [form]);

  const closeForm = useCallback(() => {
    setFormOpen(false);
  }, []);

  const handleSubmit = useCallback(async () => {
    try {
      const values = await form.validateFields();
      const payload = toPayload(values);
      await createSeries.mutateAsync(payload);
      message.success('Serie creada');
      setPage(1);
      closeForm();
    } catch (err) {
      // Error de validación del formulario: AntD ya lo muestra.
      if (err && typeof err === 'object' && 'errorFields' in err) return;
      const msg = err instanceof Error ? err.message : 'Error al guardar la serie';
      message.error(msg);
    }
  }, [form, createSeries, closeForm]);

  const handleArchive = useCallback(
    async (record: Series) => {
      try {
        await archiveSeries.mutateAsync(String(record.id));
        message.success('Serie archivada');
      } catch (err) {
        const msg = err instanceof Error ? err.message : 'Error al archivar la serie';
        message.error(msg);
      }
    },
    [archiveSeries],
  );

  const archivingSeriesId =
    archiveSeries.variables === undefined ? undefined : String(archiveSeries.variables);

  const columns: ColumnsType<Series> = useMemo(
    () => [
      {
        title: 'Título',
        dataIndex: 'title',
        key: 'title',
        render: (title: string) => <span>{title}</span>,
      },
      {
        title: 'Tipo',
        dataIndex: 'type',
        key: 'type',
        width: 130,
        render: (type: SeriesType) => <Tag>{SERIES_TYPE_LABELS[type] ?? type}</Tag>,
      },
      {
        title: 'Estado',
        dataIndex: 'status',
        key: 'status',
        width: 120,
        render: (status: SeriesStatus) => (
          <Tag color={SERIES_STATUS_COLORS[status] ?? 'default'}>
            {SERIES_STATUS_LABELS[status] ?? status}
          </Tag>
        ),
      },
      {
        title: 'Episodios',
        dataIndex: 'episodes_count',
        key: 'episodes_count',
        width: 110,
        render: (count: number | null | undefined) =>
          typeof count === 'number' ? count : '—',
      },
      {
        title: 'Último episodio',
        dataIndex: 'last_episode_at',
        key: 'last_episode_at',
        width: 150,
        render: (value: string | null | undefined) => formatEpisodeDate(value),
      },
      {
        title: 'Acciones',
        key: 'actions',
        width: 260,
        render: (_: unknown, record: Series) => (
          <Space size="small">
            <Button size="small" aria-label={`Editar ${record.title}`} onClick={() => navigate(`/admin/series/${record.slug}`)}>
              Editar
            </Button>
            {record.status === 'published' ? (
              <Button
                size="small"
                href={publicSeriesUrl(record.slug)}
                target="_blank"
                rel="noreferrer"
                aria-label={`Mostrar ${record.title}`}
              >
                Mostrar
              </Button>
            ) : null}
            <Popconfirm
              title="¿Archivar esta serie?"
              description="Podrás restaurarla cambiándole el estado desde el filtro."
              okText="Archivar"
              cancelText="Cancelar"
              onConfirm={() => void handleArchive(record)}
            >
              <Button
                size="small"
                aria-label={`Archivar ${record.title}`}
                loading={archiveSeries.isPending && archivingSeriesId === String(record.id)}
              >
                Archivar
              </Button>
            </Popconfirm>
          </Space>
        ),
      },
    ],
    [navigate, handleArchive, archiveSeries.isPending, archivingSeriesId],
  );

  const formNode = (
    <Form<SeriesFormValues> form={form} layout="vertical">
      <Form.Item
        label="Título"
        name="title"
        rules={[{ required: true, message: 'El título es obligatorio' }]}
      >
        <Input placeholder="Nombre de la serie" />
      </Form.Item>
      <Form.Item
        label="Slug"
        name="slug"
        rules={[{ required: true, message: 'El slug es obligatorio' }]}
        extra="Identificador en la URL (ej. atareao-con-linux)."
      >
        <Input placeholder="mi-serie" />
      </Form.Item>
      <Form.Item
        label="Tipo"
        name="type"
        rules={[{ required: true, message: 'El tipo es obligatorio' }]}
      >
        <SeriesTypeField
          value={form.getFieldValue('type') as SeriesKind | undefined}
          onChange={(type) => form.setFieldValue('type', type)}
        />
      </Form.Item>
      <Form.Item label="Descripción" name="description">
        <TextArea rows={3} placeholder="Descripción breve de la serie" />
      </Form.Item>
      <Form.Item
        label="Estado"
        name="status"
        rules={[{ required: true, message: 'El estado es obligatorio' }]}
      >
        <Select
          options={(Object.keys(SERIES_STATUS_LABELS) as SeriesStatus[]).map((value) => ({
            value,
            label: SERIES_STATUS_LABELS[value],
          }))}
        />
      </Form.Item>
      <FormField
        label="Plantilla de la landing"
        htmlFor="series-template"
        extra={
          templatesError ? (
            <div style={{ color: '#ff4d4f' }}>{templatesError}</div>
          ) : (
            <div style={{ color: '#8c8c8c', fontSize: 12 }}>
              Plantilla HTML para la página de inicio de la serie.
            </div>
          )
        }
      >
        <Form.Item name="template" noStyle>
          <Select
            id="series-template"
            aria-label="Plantilla de la landing"
            loading={templatesLoading}
            options={[
              ...templates
                .filter((t) => t.selectable_series === true)
                .map((t) => ({ value: t.name, label: t.name })),
              // Si el valor guardado no está en la lista seleccionable, conservarlo.
              ...(form.getFieldValue('template') &&
              !templates.some((t) => t.selectable_series === true && t.name === form.getFieldValue('template'))
                ? [{ value: form.getFieldValue('template'), label: `${form.getFieldValue('template')} (guardada)` }]
                : []),
            ]}
          />
        </Form.Item>
      </FormField>
      <FormField
        label="Plantilla por defecto de episodios"
        htmlFor="series-episode-template"
        extra={
          templatesError ? (
            <div style={{ color: '#ff4d4f' }}>{templatesError}</div>
          ) : (
            <div style={{ color: '#8c8c8c', fontSize: 12 }}>
              Plantilla para los episodios nuevos de esta serie. «Automática» usa la del tipo.
            </div>
          )
        }
      >
        <Form.Item
          name="episode_template"
          noStyle
          getValueProps={(v: string | null) => ({ value: v ?? '__automatic__' })}
          getValueFromEvent={(v: string | null | undefined) => (v === '__automatic__' ? null : (v ?? null))}
        >
          <Select
            id="series-episode-template"
            aria-label="Plantilla por defecto de episodios"
            loading={templatesLoading}
            options={[
              { value: '__automatic__', label: 'Automática por tipo de serie' },
              ...templates
                .filter((t) => t.selectable === true)
                .map((t) => ({ value: t.name, label: t.name })),
              // Si el valor guardado no está en la lista seleccionable, conservarlo.
              ...(form.getFieldValue('episode_template') &&
              !templates.some((t) => t.selectable === true && t.name === form.getFieldValue('episode_template'))
                ? [{ value: form.getFieldValue('episode_template'), label: `${form.getFieldValue('episode_template')} (guardada)` }]
                : []),
            ]}
          />
        </Form.Item>
      </FormField>
    </Form>
  );

  const saving = createSeries.isPending;

  return (
    <div>
      <PageHeader title="Series" />

      {error ? (
        <Alert
          type="error"
          showIcon
          style={{ marginBottom: 16 }}
          message="Error al cargar series"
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
          aria-label="Filtrar por tipo"
          style={{ width: isMobile ? '100%' : 200 }}
          value={typeFilter}
          options={SERIES_TYPE_FILTER_OPTIONS}
          onChange={(v: string) => {
            setTypeFilter(v);
            setPage(1);
          }}
        />
        <Select
          aria-label="Filtrar por estado"
          style={{ width: isMobile ? '100%' : 200 }}
          value={statusFilter}
          options={SERIES_STATUS_FILTER_OPTIONS}
          onChange={(v: string) => {
            setStatusFilter(v);
            setPage(1);
          }}
        />
        <Button
          type="primary"
          onClick={openCreate}
          style={isMobile ? { width: '100%' } : { marginLeft: 'auto' }}
        >
          Nueva serie
        </Button>
      </div>

      <div style={{ width: '100%', overflowX: isMobile ? 'auto' : undefined }}>
        <Table<Series>
          rowKey="id"
          loading={isLoading}
          dataSource={items}
          columns={columns}
          pagination={false}
          scroll={{ x: 'max-content' }}
          locale={{ emptyText: isLoading ? ' ' : 'No hay series que mostrar' }}
        />
      </div>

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

      {isMobile ? (
        <Drawer
          title="Nueva serie"
          open={formOpen}
          onClose={closeForm}
          placement="right"
          width="100%"
          extra={
            <Space>
              <Button onClick={closeForm}>Cancelar</Button>
              <Button type="primary" onClick={() => void handleSubmit()} loading={saving}>
                Crear
              </Button>
            </Space>
          }
        >
          {formNode}
        </Drawer>
      ) : (
        <Modal
          title="Nueva serie"
          open={formOpen}
          onCancel={closeForm}
          onOk={() => void handleSubmit()}
          confirmLoading={saving}
          okText="Crear"
          cancelText="Cancelar"
          destroyOnClose
        >
          {formNode}
        </Modal>
      )}

      {items.length === 0 && !isLoading && !error ? (
        <Text type="secondary" style={{ display: 'none' }}>
          {/* El estado vacío lo gestiona la tabla */}
        </Text>
      ) : null}
    </div>
  );
}
