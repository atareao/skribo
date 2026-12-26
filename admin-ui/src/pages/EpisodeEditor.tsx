import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import {
  Alert,
  Button,
  DatePicker,
  Empty,
  Input,
  InputNumber,
  Modal,
  Result,
  Select,
  Skeleton,
  Space,
  Tabs,
  Typography,
  message,
} from 'antd';
import PageHeader from '../components/PageHeader.tsx';
import MarkdownEditor from '../components/MarkdownEditor.tsx';
import EpisodeMetaForm from '../components/EpisodeMetaForm';
import type { EpisodeMetaValue } from '../components/EpisodeMetaForm';
import TemplateSection from '../components/post-editor/TemplateSection.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { useDeleteEpisode, useEpisode, usePublishEpisode, useUpdateEpisode } from '../hooks/useEpisodes';
import { useSeries } from '../hooks/useSeries';
import type { EpisodeStatus, NewEpisodePayload, SeriesType } from '../types/content';
import { listTemplates } from '../api/templates.ts';
import type { TemplateSummary } from '../types/templates.ts';
import { parsePublishedAt, validateEpisodeSlug } from './episode-helpers';
import type { Dayjs } from 'dayjs';

const { Text } = Typography;
const { TextArea } = Input;

const STATUS_OPTIONS: { value: EpisodeStatus; label: string }[] = [
  { value: 'draft', label: 'Borrador' },
  { value: 'published', label: 'Publicado' },
  { value: 'scheduled', label: 'Programado' },
  { value: 'archived', label: 'Archivado' },
];

const TYPE_LABELS: Record<string, string> = {
  post: 'Artículos',
  podcast: 'Podcast',
  show: 'Vídeo',
  lesson: 'Lección',
  newsletter: 'Newsletter',
};

type TabKey = 'contenido' | 'metadatos' | 'seo' | 'publicacion';

interface EpisodeFormState {
  title: string;
  slug: string;
  excerpt: string;
  content_md: string;
  season: number | null;
  number: number | null;
  series_id: number | null;
  meta: EpisodeMetaValue | null;
  seo_title: string;
  seo_description: string;
  seo_json_ld: string;
  status: EpisodeStatus;
  published_at: Dayjs | null;
  scheduled_at: Dayjs | null;
  template: string | null;
}

function buildPayload(form: EpisodeFormState): NewEpisodePayload {
  return {
    title: form.title.trim(),
    slug: form.slug.trim() || null,
    excerpt: form.excerpt.trim() || null,
    content_md: form.content_md,
    season: form.season,
    number: form.number,
    meta: (form.meta as unknown as Record<string, unknown> | null) ?? null,
    seo_title: form.seo_title.trim() || null,
    seo_description: form.seo_description.trim() || null,
    seo_json_ld: form.seo_json_ld.trim() || null,
    status: form.status,
    published_at: form.published_at ? form.published_at.toISOString() : null,
    // scheduled_at solo se envía cuando el estado es 'scheduled';
    // en otro caso se envía null para que el backend respete la transición.
    scheduled_at:
      form.status === 'scheduled'
        ? (form.scheduled_at ? form.scheduled_at.toISOString() : null)
        : null,
    template: form.template,
  };
}

function Field({
  label,
  htmlFor,
  extra,
  error,
  children,
}: {
  label: string;
  htmlFor?: string;
  extra?: string;
  error?: string | null;
  children: React.ReactNode;
}) {
  return (
    <div style={{ marginBottom: 16 }}>
      <label
        htmlFor={htmlFor}
        style={{ display: 'block', fontWeight: 600, marginBottom: 4 }}
      >
        {label}
      </label>
      {children}
      {error ? (
        <Text type="danger" style={{ display: 'block', marginTop: 4, fontSize: 12 }}>
          {error}
        </Text>
      ) : extra ? (
        <Text type="secondary" style={{ display: 'block', marginTop: 4, fontSize: 12 }}>
          {extra}
        </Text>
      ) : null}
    </div>
  );
}

/**
 * Editor de episodio (`/admin/episodes/:id`) con 4 pestañas:
 * Contenido, Metadatos, SEO y Publicación. Mobile-First: los campos ocupan
 * el 100% del ancho y las acciones se envuelven en pantallas pequeñas.
 */
export default function EpisodeEditor() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const isMobile = useIsMobile();

  const parsedId = id ? Number(id) : NaN;
  const episodeId = Number.isFinite(parsedId) && parsedId > 0 ? parsedId : undefined;

  const { data: episode, isLoading, error } = useEpisode(episodeId);
  const { data: seriesData } = useSeries({ limit: 200, offset: 0 });
  const updateEpisode = useUpdateEpisode();
  const publishEpisode = usePublishEpisode();
  const deleteEpisode = useDeleteEpisode();

  const [activeTab, setActiveTab] = useState<TabKey>('contenido');
  const [form, setForm] = useState<EpisodeFormState>({
    title: '',
    slug: '',
    excerpt: '',
    content_md: '',
    season: 1,
    number: 1,
    series_id: null,
    meta: null,
    seo_title: '',
    seo_description: '',
    seo_json_ld: '',
    status: 'draft',
    published_at: null,
    scheduled_at: null,
    template: null,
  });

  // Plantillas disponibles para el selector de plantilla del episodio.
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

  // Sincroniza el formulario cuando llega/cambia el episodio (p.ej. tras PUT).
  const lastSyncKey = useRef<string | null>(null);
  const syncKey = episode ? `${episode.id}:${episode.updated_at ?? ''}:${episode.published_at ?? ''}` : null;
  useEffect(() => {
    if (!episode || syncKey === null || syncKey === lastSyncKey.current) return;
    lastSyncKey.current = syncKey;
    setForm({
      title: episode.title,
      slug: episode.slug ?? '',
      excerpt: episode.excerpt ?? '',
      content_md: episode.content_md ?? '',
      season: episode.season ?? null,
      number: episode.number ?? null,
      series_id: episode.series_id ?? null,
      meta: (episode.meta as unknown as EpisodeMetaValue | null) ?? null,
      seo_title: episode.seo_title ?? '',
      seo_description: episode.seo_description ?? '',
      seo_json_ld: episode.seo_json_ld ?? '',
      status: episode.status,
      published_at: parsePublishedAt(episode.published_at),
      scheduled_at: parsePublishedAt(episode.scheduled_at),
      template: episode.template ?? null,
    });
  }, [episode, syncKey]);

  const slugError = useMemo(() => validateEpisodeSlug(form.slug), [form.slug]);

  const seriesItems = useMemo(() => seriesData?.items ?? [], [seriesData]);

  const seriesType = useMemo<SeriesType | string>(() => {
    const found = seriesItems.find((s) => s.id === form.series_id);
    return found?.type ?? 'post';
  }, [seriesItems, form.series_id]);

  const seriesOptions = useMemo(
    () =>
      seriesItems.map((s) => ({
        value: s.id,
        label: `${s.title} (${TYPE_LABELS[s.type] ?? s.type})`,
      })),
    [seriesItems],
  );

  const patchForm = useCallback((patch: Partial<EpisodeFormState>) => {
    setForm((prev) => ({ ...prev, ...patch }));
  }, []);

  const handleSave = useCallback(async () => {
    if (!episode) return;
    if (!form.title.trim()) {
      message.error('El título es obligatorio');
      setActiveTab('contenido');
      return;
    }
    if (slugError) {
      message.error(slugError);
      setActiveTab('contenido');
      return;
    }
    const seriesChanged = form.series_id !== null && form.series_id !== episode.series_id;
    try {
      await updateEpisode.mutateAsync({ id: episode.id, payload: buildPayload(form) });
      if (seriesChanged) {
        message.warning('Cambiar de serie no está soportado por la API; el episodio se guardó en su serie original.');
      } else {
        message.success('Episodio guardado');
      }
    } catch (err) {
      message.error(err instanceof Error ? err.message : 'Error al guardar el episodio');
    }
  }, [episode, form, slugError, updateEpisode]);

  const handlePublish = useCallback(async () => {
    if (!episode) return;
    if (slugError || !form.title.trim()) {
      message.error(!form.title.trim() ? 'El título es obligatorio' : slugError ?? '');
      setActiveTab('contenido');
      return;
    }
    try {
      await publishEpisode.mutateAsync(episode.id);
      message.success('Episodio publicado');
    } catch (err) {
      message.error(err instanceof Error ? err.message : 'Error al publicar el episodio');
    }
  }, [episode, form, slugError, publishEpisode]);

  const handleUnpublish = useCallback(async () => {
    if (!episode) return;
    try {
      await updateEpisode.mutateAsync({
        id: episode.id,
        payload: { ...buildPayload(form), status: 'draft' },
      });
      message.success('Episodio despublicado (borrador)');
    } catch (err) {
      message.error(err instanceof Error ? err.message : 'Error al despublicar el episodio');
    }
  }, [episode, form, updateEpisode]);

  const handleDelete = useCallback(() => {
    if (!episode) return;
    Modal.confirm({
      title: 'Eliminar episodio',
      content: `¿Seguro que quieres eliminar «${episode.title}»? Esta acción no se puede deshacer.`,
      okText: 'Eliminar',
      okButtonProps: { danger: true },
      cancelText: 'Cancelar',
      onOk: async () => {
        try {
          await deleteEpisode.mutateAsync(episode.id);
          message.success('Episodio eliminado');
          navigate('/admin/episodes');
        } catch (err) {
          message.error(err instanceof Error ? err.message : 'Error al eliminar el episodio');
        }
      },
    });
  }, [episode, deleteEpisode, navigate]);

  if (!episodeId) {
    return (
      <Result
        status="404"
        title="Episodio no encontrado"
        extra={
          <Button type="primary" onClick={() => navigate('/admin/episodes')}>
            Volver a episodios
          </Button>
        }
      />
    );
  }

  if (isLoading) {
    return (
      <div aria-busy="true" aria-label="Cargando episodio">
        <Skeleton active title paragraph={{ rows: 8 }} />
      </div>
    );
  }

  if (error) {
    const rawMessage = error instanceof Error ? error.message : String(error);
    if (/no encontrado|404/i.test(rawMessage)) {
      return (
        <Result
          status="404"
          title="Episodio no encontrado"
          subTitle="El episodio que buscas no existe o ha sido eliminado."
          extra={
            <Button type="primary" onClick={() => navigate('/admin/episodes')}>
              Volver a episodios
            </Button>
          }
        />
      );
    }
    return (
      <Alert
        type="error"
        showIcon
        message="Error al cargar el episodio"
        description={rawMessage}
      />
    );
  }

  if (!episode) {
    return <Empty description="Episodio no encontrado" />;
  }

  const seriesChanged = form.series_id !== null && form.series_id !== episode.series_id;

  const actions = (
    <Space wrap size={isMobile ? 'small' : 'middle'}>
      <Button danger onClick={handleDelete} loading={deleteEpisode.isPending}>
        Eliminar
      </Button>
      {episode.status === 'published' ? (
        <Button onClick={() => void handleUnpublish()} loading={updateEpisode.isPending}>
          Despublicar
        </Button>
      ) : (
        <Button onClick={() => void handlePublish()} loading={publishEpisode.isPending}>
          Publicar ahora
        </Button>
      )}
      <Button type="primary" onClick={() => void handleSave()} loading={updateEpisode.isPending}>
        Guardar cambios
      </Button>
    </Space>
  );

  const contentTab = (
    <div style={{ maxWidth: 820, width: '100%' }}>
      <Field label="Título" htmlFor="episode-title">
        <Input
          id="episode-title"
          aria-label="Título del episodio"
          placeholder="Título del episodio"
          value={form.title}
          onChange={(e) => patchForm({ title: e.target.value })}
        />
      </Field>
      <Field
        label="Slug"
        htmlFor="episode-slug"
        error={slugError}
        extra="Si se deja vacío se deriva del título."
      >
        <Input
          id="episode-slug"
          aria-label="Slug del episodio"
          status={slugError ? 'error' : undefined}
          placeholder="slug-del-episodio"
          value={form.slug}
          onChange={(e) => patchForm({ slug: e.target.value })}
        />
      </Field>
      <Field label="Extracto" htmlFor="episode-excerpt">
        <TextArea
          id="episode-excerpt"
          aria-label="Extracto del episodio"
          rows={3}
          placeholder="Resumen corto del episodio"
          value={form.excerpt}
          onChange={(e) => patchForm({ excerpt: e.target.value })}
        />
      </Field>
      <div>
        <Text strong style={{ display: 'block', marginBottom: 8 }}>
          Contenido
        </Text>
        <MarkdownEditor
          value={form.content_md}
          onChange={(next) => patchForm({ content_md: next })}
          placeholder="Contenido del episodio en Markdown..."
        />
      </div>
      <TemplateSection
        templateName={form.template}
        templates={templates}
        loading={templatesLoading}
        loadError={templatesError}
        onTemplateNameChange={(v) => setForm((f) => ({ ...f, template: v }))}
      />
    </div>
  );

  const metaTab = (
    <div style={{ maxWidth: 820, width: '100%' }}>
      <Field label="Serie">
        <Select<number>
          aria-label="Serie"
          style={{ width: '100%' }}
          value={form.series_id ?? undefined}
          onChange={(value) => patchForm({ series_id: value })}
          options={seriesOptions}
          showSearch
          optionFilterProp="label"
          notFoundContent="No hay series"
        />
      </Field>
      {seriesChanged ? (
        <Alert
          type="warning"
          showIcon
          style={{ marginBottom: 16 }}
          message="Cambiar de serie no está soportado por la API de actualización; el episodio se guardará en su serie original."
        />
      ) : null}
      <Space wrap size="middle" style={{ display: 'flex' }}>
        <Field label="Temporada" htmlFor="episode-season">
          <InputNumber
            id="episode-season"
            aria-label="Temporada"
            min={1}
            style={{ width: isMobile ? '100%' : 160 }}
            value={form.season}
            onChange={(n) => patchForm({ season: typeof n === 'number' ? n : null })}
          />
        </Field>
        <Field label="Número de episodio" htmlFor="episode-number">
          <InputNumber
            id="episode-number"
            aria-label="Número de episodio"
            min={1}
            style={{ width: isMobile ? '100%' : 160 }}
            value={form.number}
            onChange={(n) => patchForm({ number: typeof n === 'number' ? n : null })}
          />
        </Field>
      </Space>
      <div style={{ marginTop: 8 }}>
        <Text strong style={{ display: 'block', marginBottom: 8 }}>
          Metadatos del episodio
        </Text>
        <EpisodeMetaForm
          seriesType={seriesType}
          value={form.meta}
          onChange={(meta) => patchForm({ meta })}
        />
      </div>
    </div>
  );

  const seoTab = (
    <div style={{ maxWidth: 820, width: '100%' }}>
      <Field label="Título SEO" htmlFor="episode-seo-title">
        <Input
          id="episode-seo-title"
          aria-label="Título SEO"
          placeholder="(opcional; si se deja vacío se usa el título)"
          value={form.seo_title}
          onChange={(e) => patchForm({ seo_title: e.target.value })}
        />
      </Field>
      <Field label="Descripción SEO" htmlFor="episode-seo-description">
        <TextArea
          id="episode-seo-description"
          aria-label="Descripción SEO"
          rows={3}
          placeholder="(opcional)"
          value={form.seo_description}
          onChange={(e) => patchForm({ seo_description: e.target.value })}
        />
      </Field>
      <Field label="JSON-LD" htmlFor="episode-seo-json-ld">
        <TextArea
          id="episode-seo-json-ld"
          aria-label="JSON-LD SEO"
          rows={6}
          style={{ fontFamily: 'monospace' }}
          placeholder='{"@context":"https://schema.org", ...}'
          value={form.seo_json_ld}
          onChange={(e) => patchForm({ seo_json_ld: e.target.value })}
        />
      </Field>
    </div>
  );

  const publishTab = (
    <div style={{ maxWidth: 820, width: '100%' }}>
      <Field label="Estado" htmlFor="episode-status">
        <Select<EpisodeStatus>
          id="episode-status"
          aria-label="Estado"
          style={{ width: '100%' }}
          value={form.status}
          onChange={(status) => patchForm({ status })}
          options={STATUS_OPTIONS}
        />
      </Field>
      <Field
        label="Fecha de publicación"
        htmlFor="episode-published-at"
        extra="Se fija al usar «Publicar ahora». El guardado envía el valor a la API."
      >
        <DatePicker
          id="episode-published-at"
          aria-label="Fecha de publicación"
          style={{ width: '100%' }}
          showTime
          allowClear
          value={form.published_at}
          onChange={(value) => patchForm({ published_at: value })}
        />
      </Field>
      <Field
        label="Fecha programación"
        htmlFor="episode-scheduled-at"
        extra="Solo efectivo cuando el estado es 'Programado'. El guardado envía el valor a la API."
      >
        <DatePicker
          id="episode-scheduled-at"
          aria-label="Fecha de programación"
          style={{ width: '100%' }}
          showTime
          allowClear
          value={form.scheduled_at}
          onChange={(value) => patchForm({ scheduled_at: value })}
        />
      </Field>
      <Alert
        type="info"
        showIcon
        message="Publicación"
        description="«Publicar ahora» usa el endpoint dedicado de publicación y fija la fecha actual. Para despublicar se guarda el estado como borrador. El estado Programado requiere fecha efectiva."
      />
    </div>
  );

  const tabItems = [
    { key: 'contenido', label: 'Contenido', children: contentTab },
    { key: 'metadatos', label: 'Metadatos', children: metaTab },
    { key: 'seo', label: 'SEO', children: seoTab },
    { key: 'publicacion', label: 'Publicación', children: publishTab },
  ];

  return (
    <div>
      <PageHeader
        title={episode.title || 'Editor de episodio'}
        description={`Episodio ${episode.number} · Temporada ${episode.season}`}
        extra={actions}
      />

      <Tabs
        activeKey={activeTab}
        onChange={(key) => setActiveTab(key as TabKey)}
        items={tabItems}
        tabBarGutter={isMobile ? 12 : 24}
        tabBarStyle={{ whiteSpace: 'nowrap' }}
      />
    </div>
  );
}
