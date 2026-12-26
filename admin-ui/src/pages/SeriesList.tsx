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
import { useSeries, useCreateSeries, useUpdateSeries, useDeleteSeries } from '../hooks/useSeries';
import type { NewSeriesPayload, Series, SeriesStatus, SeriesType } from '../types/content';
import { listTemplates } from '../api/templates.ts';
import type { TemplateSummary } from '../types/templates.ts';

function SeriesTypeField(props: { value?: SeriesKind; onChange?: (type: SeriesKind) => void }) {
  return <SeriesTypeSelector value={props.value ?? 'post'} onChange={props.onChange ?? (() => undefined)} />;
}

const { Text } = Typography;
const { TextArea } = Input;

const TYPE_FILTER_OPTIONS: { value: string; label: string }[] = [
  { value: '', label: 'Todos los tipos' },
  { value: 'post', label: 'Artículos' },
  { value: 'podcast', label: 'Podcast' },
  { value: 'show', label: 'Vídeo' },
  { value: 'lesson', label: 'Lección' },
  { value: 'newsletter', label: 'Newsletter' },
];

const STATUS_FILTER_OPTIONS: { value: string; label: string }[] = [
  { value: '', label: 'Todos los estados' },
  { value: 'active', label: 'Activa' },
  { value: 'archived', label: 'Archivada' },
];

const TYPE_LABELS: Record<string, string> = {
  post: 'Artículos',
  podcast: 'Podcast',
  show: 'Vídeo',
  lesson: 'Lección',
  newsletter: 'Newsletter',
};

const STATUS_META: Record<SeriesStatus, { color: string; label: string }> = {
  active: { color: 'green', label: 'Activa' },
  archived: { color: 'orange', label: 'Archivada' },
};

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
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(10);

  const [formOpen, setFormOpen] = useState(false);
  const [editing, setEditing] = useState<Series | null>(null);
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
  });

  const createSeries = useCreateSeries();
  const updateSeries = useUpdateSeries();
  const deleteSeries = useDeleteSeries();

  const items = data?.items ?? [];
  const total = data?.total ?? 0;

  // Si la página actual queda vacía tras borrar, retroceder.
  useEffect(() => {
    if (!isLoading && items.length === 0 && page > 1 && total > 0) {
      setPage((p) => Math.max(1, p - 1));
    }
  }, [isLoading, items.length, page, total]);

  const openCreate = useCallback(() => {
    setEditing(null);
    form.setFieldsValue({
      slug: '',
      type: 'post',
      title: '',
      description: '',
      status: 'active',
      template: 'series.html',
      episode_template: null,
    });
    setFormOpen(true);
  }, [form]);

  const openEdit = useCallback(
    (record: Series) => {
      setEditing(record);
      const type: SeriesKind =
        record.type === 'podcast' || record.type === 'show' ? record.type : 'post';
      form.setFieldsValue({
        slug: record.slug,
        type,
        title: record.title,
        description: record.description ?? '',
        status: record.status,
        template: record.template ?? 'series.html',
        episode_template: record.episode_template ?? null,
      });
      setFormOpen(true);
    },
    [form],
  );

  const closeForm = useCallback(() => {
    setFormOpen(false);
    setEditing(null);
  }, []);

  const handleSubmit = useCallback(async () => {
    try {
      const values = await form.validateFields();
      const payload = toPayload(values);
      if (editing) {
        await updateSeries.mutateAsync({ id: String(editing.id), payload });
        message.success('Serie actualizada');
      } else {
        await createSeries.mutateAsync(payload);
        message.success('Serie creada');
        setPage(1);
      }
      closeForm();
    } catch (err) {
      // Error de validación del formulario: AntD ya lo muestra.
      if (err && typeof err === 'object' && 'errorFields' in err) return;
      const msg = err instanceof Error ? err.message : 'Error al guardar la serie';
      message.error(msg);
    }
  }, [form, editing, updateSeries, createSeries, closeForm]);

  const handleDelete = useCallback(
    async (record: Series) => {
      try {
        await deleteSeries.mutateAsync(String(record.id));
        message.success('Serie borrada');
      } catch (err) {
        const msg = err instanceof Error ? err.message : 'Error al borrar la serie';
        message.error(msg);
      }
    },
    [deleteSeries],
  );

  const deletingSeriesId =
    deleteSeries.variables === undefined ? undefined : String(deleteSeries.variables);

  const columns: ColumnsType<Series> = useMemo(
    () => [
      {
        title: 'Título',
        dataIndex: 'title',
        key: 'title',
        render: (title: string, record: Series) => (
          <Button type="link" style={{ padding: 0, height: 'auto' }} onClick={() => navigate(`/admin/series/${record.id}`)}>
            {title}
          </Button>
        ),
      },
      {
        title: 'Tipo',
        dataIndex: 'type',
        key: 'type',
        width: 130,
        render: (type: SeriesType) => <Tag>{TYPE_LABELS[type] ?? type}</Tag>,
      },
      {
        title: 'Estado',
        dataIndex: 'status',
        key: 'status',
        width: 120,
        render: (status: SeriesStatus) => {
          const meta = STATUS_META[status] ?? { color: 'default', label: status };
          return <Tag color={meta.color}>{meta.label}</Tag>;
        },
      },
      {
        title: 'Episodios',
        key: 'episodes_count',
        width: 110,
        render: (_: unknown, record: Series) => {
          const r = record as Series & { episodes_count?: number };
          return typeof r.episodes_count === 'number' ? r.episodes_count : '—';
        },
      },
      {
        title: 'Acciones',
        key: 'actions',
        width: 180,
        render: (_: unknown, record: Series) => (
          <Space size="small">
            <Button size="small" aria-label={`Editar ${record.title}`} onClick={() => openEdit(record)}>
              Editar
            </Button>
            <Popconfirm
              title="¿Borrar esta serie?"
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
                loading={deleteSeries.isPending && deletingSeriesId === String(record.id)}
              >
                Borrar
              </Button>
            </Popconfirm>
          </Space>
        ),
      },
    ],
    [navigate, openEdit, handleDelete, deleteSeries.isPending, deletingSeriesId],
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
          options={[
            { value: 'active', label: 'Activa' },
            { value: 'archived', label: 'Archivada' },
          ]}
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

  const saving = createSeries.isPending || updateSeries.isPending;
  const formTitle = editing ? `Editar serie: ${editing.title}` : 'Nueva serie';

  return (
    <div>
      <PageHeader
        title="Series"
        description="Gestiona las series de contenido (artículos, podcast, vídeo)."
        extra={
          <Button type="primary" onClick={openCreate}>
            Nueva serie
          </Button>
        }
      />

      {error ? (
        <Alert
          type="error"
          showIcon
          style={{ marginBottom: 16 }}
          message="Error al cargar series"
          description={error instanceof Error ? error.message : String(error)}
        />
      ) : null}

      <div style={{ display: 'flex', flexWrap: 'wrap', gap: 8, marginBottom: 16 }}>
        <Select
          aria-label="Filtrar por tipo"
          style={{ width: isMobile ? '100%' : 200 }}
          value={typeFilter}
          options={TYPE_FILTER_OPTIONS}
          onChange={(v: string) => {
            setTypeFilter(v);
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
          title={formTitle}
          open={formOpen}
          onClose={closeForm}
          placement="right"
          width="100%"
          extra={
            <Space>
              <Button onClick={closeForm}>Cancelar</Button>
              <Button type="primary" onClick={() => void handleSubmit()} loading={saving}>
                {editing ? 'Guardar' : 'Crear'}
              </Button>
            </Space>
          }
        >
          {formNode}
        </Drawer>
      ) : (
        <Modal
          title={formTitle}
          open={formOpen}
          onCancel={closeForm}
          onOk={() => void handleSubmit()}
          confirmLoading={saving}
          okText={editing ? 'Guardar' : 'Crear'}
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
