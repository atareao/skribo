import { useCallback, useEffect, useMemo, useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import {
  Alert,
  Button,
  Drawer,
  Form,
  Input,
  InputNumber,
  Modal,
  Pagination,
  Select,
  Space,
  Table,
  Tabs,
  Tag,
  Typography,
  message,
} from 'antd';
import type { ColumnsType } from 'antd/es/table';
import PageHeader from '../components/PageHeader.tsx';
import MarkdownEditor from '../components/MarkdownEditor.tsx';
import EpisodeMetaForm from '../components/EpisodeMetaForm';
import type { EpisodeMetaValue } from '../components/EpisodeMetaForm';
import FormField from '../components/FormField.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { useSiteUrl } from '../hooks/useSiteUrl';
import { useSeriesDetail, useUpdateSeries } from '../hooks/useSeries';
import { useEpisodes, useCreateEpisode, usePublishEpisode, useUpdateEpisode } from '../hooks/useEpisodes';
import type { Episode, NewEpisodePayload, NewSeriesPayload, SeriesStatus } from '../types/content';
import { SERIES_STATUS_LABELS } from '../utils/series-labels.ts';
import { listTemplates } from '../api/templates.ts';
import type { TemplateSummary } from '../types/templates.ts';

const { Text } = Typography;
const { TextArea } = Input;

/** Campos ordenables de episodios (#120); whitelist coincidente con el backend. */
type EpisodeSortField = 'season' | 'number' | 'status' | 'title';

const EPISODE_SORT_OPTIONS: { value: EpisodeSortField; label: string }[] = [
  { value: 'season', label: 'Temporada' },
  { value: 'number', label: 'Número' },
  { value: 'status', label: 'Estado' },
  { value: 'title', label: 'Título' },
];

const EPISODE_STATUS_OPTIONS: { value: string; label: string }[] = [
  { value: 'draft', label: 'Borrador' },
  { value: 'published', label: 'Publicado' },
  { value: 'scheduled', label: 'Programado' },
  { value: 'archived', label: 'Archivado' },
];

const EPISODE_STATUS_COLORS: Record<string, string> = {
  draft: 'default',
  published: 'green',
  scheduled: 'blue',
  archived: 'orange',
};

function episodeStatusLabel(status: string): string {
  return EPISODE_STATUS_OPTIONS.find((o) => o.value === status)?.label ?? status;
}

/**
 * URL pública de un episodio: `/<series-slug>/<episode-slug|number>/`
 * (convención del backend `episode_public_n`: si el episodio no tiene slug, se
 * usa su número). En dev Vite apunta al backend (mismo patrón que SeriesList).
 */
function publicEpisodeUrl(seriesSlug: string, episode: Episode): string {
  const segment = episode.slug && episode.slug.trim() !== '' ? episode.slug : String(episode.number);
  const path = `/${seriesSlug}/${segment}/`;
  return import.meta.env.DEV ? `http://127.0.0.1:8080${path}` : path;
}

/** Formatea una fecha (SQLite "YYYY-MM-DD HH:MM:SS" o RFC3339) a es-ES. */
function formatEpisodeDate(value?: string | null): string {
  if (!value) return '—';
  const d = new Date(value);
  if (Number.isNaN(d.getTime())) return value;
  return d.toLocaleDateString('es-ES', { year: 'numeric', month: '2-digit', day: '2-digit' });
}

interface SeriesGeneralForm {
  slug: string;
  title: string;
  description?: string;
  status: SeriesStatus;
  sort_order?: number | null;
  template: string;
  episode_template: string | null;
}

interface EpisodeFormValues {
  title: string;
  slug?: string;
  season?: number | null;
  number?: number | null;
  content_md: string;
  status: 'draft' | 'published' | 'archived' | 'scheduled';
}

function toSeriesPayload(
  base: {
    slug: string;
    type: string;
    title: string;
    description?: string | null;
    description_html?: string | null;
    cover_image?: string | null;
    seo_title?: string | null;
    seo_description?: string | null;
    seo_json_ld?: string | null;
    intro_content_md?: string | null;
    intro_content_html?: string | null;
    allow_comments_on_intro?: boolean;
    default_season?: number;
    status: string;
    template: string;
    episode_template: string | null;
  },
  patch: Partial<NewSeriesPayload>,
): NewSeriesPayload {
  return {
    slug: patch.slug ?? base.slug,
    type: patch.type ?? base.type,
    title: patch.title ?? base.title,
    description: patch.description ?? base.description ?? null,
    description_html: patch.description_html ?? base.description_html ?? null,
    cover_image: patch.cover_image ?? base.cover_image ?? null,
    seo_title: patch.seo_title ?? base.seo_title ?? null,
    seo_description: patch.seo_description ?? base.seo_description ?? null,
    seo_json_ld: patch.seo_json_ld ?? base.seo_json_ld ?? null,
    intro_content_md: patch.intro_content_md ?? base.intro_content_md ?? null,
    intro_content_html: patch.intro_content_html ?? base.intro_content_html ?? null,
    allow_comments_on_intro: patch.allow_comments_on_intro ?? base.allow_comments_on_intro ?? true,
    default_season: patch.default_season ?? base.default_season ?? 1,
    status: patch.status ?? base.status,
    template: patch.template ?? base.template ?? 'series.html',
    episode_template: patch.episode_template ?? base.episode_template ?? null,
  };
}

export function SeriesDetail() {
  const { slug } = useParams<{ slug: string }>();
  const navigate = useNavigate();
  const isMobile = useIsMobile();
  const siteUrl = useSiteUrl();

  const { data: series, isLoading, error } = useSeriesDetail(slug);
  const updateSeries = useUpdateSeries();

  const seriesIdNum = series?.id;

  // Paginación/filtros/orden de episodios (#120): todo se resuelve en backend.
  const [epPage, setEpPage] = useState(1);
  const [epPageSize, setEpPageSize] = useState(10);
  const [epSeason, setEpSeason] = useState<number | undefined>(undefined);
  const [epStatus, setEpStatus] = useState<string | undefined>(undefined);
  const [epQ, setEpQ] = useState('');
  const [epSort, setEpSort] = useState<EpisodeSortField>('season');
  const [epOrder, setEpOrder] = useState<'asc' | 'desc'>('desc');

  const epOffset = (epPage - 1) * epPageSize;
  const { data: episodesData, isLoading: episodesLoading, error: episodesError } = useEpisodes(seriesIdNum, {
    limit: epPageSize,
    offset: epOffset,
    season: epSeason,
    status: epStatus,
    q: epQ || undefined,
    sort: epSort,
    order: epOrder,
  });
// react-query (useEpisodes) devuelve `data` reference-stable entre renders, así
// que el memo evita recrear el array `[]` en cada render y estabiliza las
// dependencias de abajo (#97).
  const episodes = useMemo(() => episodesData?.items ?? [], [episodesData]);
  const epTotal = episodesData?.total ?? 0;

  // Si la página actual queda vacía tras borrar/filtrar, retroceder.
  useEffect(() => {
    if (!episodesLoading && episodes.length === 0 && epPage > 1 && epTotal > 0) {
      setEpPage((p) => Math.max(1, p - 1));
    }
  }, [episodesLoading, episodes.length, epPage, epTotal]);

  // Temporadas disponibles para el filtro (a partir de la página actual).
  const seasonOptions = useMemo(() => {
    const seasons = Array.from(new Set(episodes.map((e) => e.season))).sort((a, b) => b - a);
    return seasons.map((season) => ({ value: season, label: `Temporada ${season}` }));
  }, [episodes]);

  const createEpisode = useCreateEpisode(seriesIdNum ?? 0);
  const publishEpisode = usePublishEpisode();
  const updateEpisode = useUpdateEpisode();

  const [generalForm] = Form.useForm<SeriesGeneralForm>();
  const [introMd, setIntroMd] = useState('');
  const [introDirty, setIntroDirty] = useState(false);
  const [seoTitle, setSeoTitle] = useState('');
  const [seoDescription, setSeoDescription] = useState('');
  const [seoDirty, setSeoDirty] = useState(false);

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

  // Episodio: modal/drawer de creación
  const [episodeFormOpen, setEpisodeFormOpen] = useState(false);
  const [episodeForm] = Form.useForm<EpisodeFormValues>();
  const [episodeMeta, setEpisodeMeta] = useState<EpisodeMetaValue | null>(null);
  const [episodeContentMd, setEpisodeContentMd] = useState('');

  useEffect(() => {
    if (series) {
      generalForm.setFieldsValue({
        slug: series.slug,
        title: series.title,
        description: series.description ?? '',
        status: series.status,
        sort_order: series.sort_order ?? 0,
        template: series.template ?? 'series.html',
        episode_template: series.episode_template ?? null,
      });
      setIntroMd(series.intro_content_md ?? '');
      setIntroDirty(false);
      setSeoTitle(series.seo_title ?? '');
      setSeoDescription(series.seo_description ?? '');
      setSeoDirty(false);
    }
  }, [series, generalForm]);

  const nextSeason = useMemo(() => {
    if (episodes.length === 0) return series?.default_season ?? 1;
    return Math.max(...episodes.map((e) => e.season ?? 1));
  }, [episodes, series?.default_season]);

  const nextNumber = useMemo(() => {
    if (episodes.length === 0) return 1;
    const sameSeason = episodes.filter((e) => (e.season ?? 1) === nextSeason);
    if (sameSeason.length === 0) return 1;
    return Math.max(...sameSeason.map((e) => e.number ?? 0)) + 1;
  }, [episodes, nextSeason]);

  const openCreateEpisode = useCallback(() => {
    episodeForm.setFieldsValue({
      title: '',
      slug: '',
      season: nextSeason,
      number: nextNumber,
      content_md: '',
      status: 'draft',
    });
    setEpisodeContentMd('');
    setEpisodeMeta(null);
    setEpisodeFormOpen(true);
  }, [episodeForm, nextSeason, nextNumber]);

  const closeEpisodeForm = useCallback(() => {
    setEpisodeFormOpen(false);
  }, []);

  const handleSaveGeneral = useCallback(async () => {
    if (!series) return;
    try {
      const values = await generalForm.validateFields();
      const newSlug = values.slug.trim();
      const payload = toSeriesPayload(series, {
        slug: newSlug,
        title: values.title.trim(),
        description: values.description?.trim() || null,
        status: values.status,
        template: values.template ?? 'series.html',
        episode_template: values.episode_template ?? null,
        // sort_order no forma parte de NewSeriesPayload; se gestiona via reorder endpoint.
      });
      await updateSeries.mutateAsync({ id: String(series.id), payload });
      // Si sort_order cambió, avisamos: el reorder de series es un endpoint distinto.
      if (values.sort_order !== (series.sort_order ?? 0)) {
        message.info('El orden (sort_order) de la serie se gestiona mediante reordenación; el resto se guardó.');
      } else {
        message.success('Datos generales guardados');
      }
      // Si el slug cambió, navegar a la nueva URL (sustituye la actual).
      if (newSlug && newSlug !== series.slug) {
        navigate(`/admin/series/${newSlug}`, { replace: true });
      }
    } catch (err) {
      if (err && typeof err === 'object' && 'errorFields' in err) return;
      message.error(err instanceof Error ? err.message : 'Error al guardar la serie');
    }
  }, [series, generalForm, updateSeries, navigate]);

  const handleSaveSeo = useCallback(async () => {
    if (!series) return;
    try {
      const payload = toSeriesPayload(series, {
        seo_title: seoTitle.trim() || null,
        seo_description: seoDescription.trim() || null,
      });
      await updateSeries.mutateAsync({ id: String(series.id), payload });
      setSeoDirty(false);
      message.success('SEO guardado');
    } catch (err) {
      message.error(err instanceof Error ? err.message : 'Error al guardar el SEO');
    }
  }, [series, seoTitle, seoDescription, updateSeries]);

  const handleSaveIntro = useCallback(async () => {
    if (!series) return;
    try {
      const payload = toSeriesPayload(series, { intro_content_md: introMd });
      await updateSeries.mutateAsync({ id: String(series.id), payload });
      setIntroDirty(false);
      message.success('Introducción guardada');
    } catch (err) {
      message.error(err instanceof Error ? err.message : 'Error al guardar la introducción');
    }
  }, [series, introMd, updateSeries]);

  const handleCreateEpisode = useCallback(async () => {
    if (!series) return;
    try {
      const values = await episodeForm.validateFields();
      const payload: NewEpisodePayload = {
        title: values.title.trim(),
        slug: values.slug?.trim() || null,
        season: values.season ?? nextSeason,
        number: values.number ?? nextNumber,
        content_md: episodeContentMd,
        status: values.status,
        meta: (episodeMeta as unknown as Record<string, unknown>) ?? null,
      };
      await createEpisode.mutateAsync(payload);
      message.success('Episodio creado');
      closeEpisodeForm();
    } catch (err) {
      if (err && typeof err === 'object' && 'errorFields' in err) return;
      message.error(err instanceof Error ? err.message : 'Error al crear el episodio');
    }
  }, [series, episodeForm, episodeContentMd, episodeMeta, nextSeason, nextNumber, createEpisode, closeEpisodeForm]);

  const handlePublishEpisode = useCallback(
    async (episodeId: number) => {
      try {
        await publishEpisode.mutateAsync(episodeId);
        message.success('Episodio publicado');
      } catch (err) {
        message.error(err instanceof Error ? err.message : 'Error al publicar el episodio');
      }
    },
    [publishEpisode],
  );

  // Botón «Borrador»: devuelve el episodio a borrador. El update del backend NO
  // preserva content_md/excerpt/seo_*/meta cuando no se envían, así que se
  // reenvía el episodio completo (el listado ya trae todos los campos) cambiando
  // solo el estado. La transición published→draft la permite la máquina de estados.
  const handleUnpublish = useCallback(
    async (episode: Episode) => {
      try {
        await updateEpisode.mutateAsync({
          id: episode.id,
          payload: {
            title: episode.title,
            content_md: episode.content_md,
            slug: episode.slug,
            season: episode.season,
            number: episode.number,
            excerpt: episode.excerpt ?? null,
            seo_title: episode.seo_title ?? null,
            seo_description: episode.seo_description ?? null,
            seo_json_ld: episode.seo_json_ld ?? null,
            meta: episode.meta ?? null,
            published_at: episode.published_at ?? null,
            scheduled_at: episode.scheduled_at ?? null,
            status: 'draft',
          },
        });
        message.success('Episodio devuelto a borrador');
      } catch (err) {
        message.error(err instanceof Error ? err.message : 'Error al devolver el episodio a borrador');
      }
    },
    [updateEpisode],
  );

  if (isLoading) {
    return <Text type="secondary">Cargando serie...</Text>;
  }

  if (error || !series) {
    return (
      <Alert
        type="error"
        showIcon
        message="Error al cargar la serie"
        description={error instanceof Error ? error.message : 'Serie no encontrada'}
      />
    );
  }

  const episodeFormNode = (
    <Form<EpisodeFormValues> form={episodeForm} layout="vertical">
      <Form.Item label="Título" name="title" rules={[{ required: true, message: 'El título es obligatorio' }]}>
        <Input placeholder="Título del episodio" />
      </Form.Item>
      <Form.Item label="Slug" name="slug">
        <Input placeholder="slug-del-episodio (opcional)" />
      </Form.Item>
      <Space style={{ display: 'flex', width: '100%' }} align="start" wrap>
        <Form.Item label="Temporada" name="season">
          <InputNumber min={1} style={{ width: isMobile ? '100%' : 140 }} />
        </Form.Item>
        <Form.Item label="Número" name="number">
          <InputNumber min={1} style={{ width: isMobile ? '100%' : 140 }} />
        </Form.Item>
      </Space>
      <Form.Item label="Estado" name="status" initialValue="draft">
        <Select
          options={[
            { value: 'draft', label: 'Borrador' },
            { value: 'published', label: 'Publicado' },
            { value: 'archived', label: 'Archivado' },
            { value: 'scheduled', label: 'Programado' },
          ]}
        />
      </Form.Item>
      <Form.Item label="Contenido">
        <MarkdownEditor
          value={episodeContentMd}
          onChange={setEpisodeContentMd}
          placeholder="Contenido del episodio en Markdown..."
          siteUrl={siteUrl}
        />
      </Form.Item>
      <Form.Item label="Metadatos del episodio">
        <EpisodeMetaForm seriesType={series.type} value={episodeMeta} onChange={setEpisodeMeta} />
      </Form.Item>
    </Form>
  );

  const episodeColumns: ColumnsType<Episode> = [
    {
      title: 'Temporada',
      key: 'season',
      width: 110,
      render: (_: unknown, ep: Episode) => ep.season,
    },
    {
      title: 'Número',
      key: 'number',
      width: 90,
      render: (_: unknown, ep: Episode) => ep.number,
    },
    {
      title: 'Título',
      key: 'title',
      render: (_: unknown, ep: Episode) => ep.title,
    },
    {
      title: 'Estado',
      key: 'status',
      width: 130,
      render: (_: unknown, ep: Episode) => (
        <Tag color={EPISODE_STATUS_COLORS[ep.status] ?? 'default'}>{episodeStatusLabel(ep.status)}</Tag>
      ),
    },
    {
      title: 'Fecha',
      key: 'date',
      width: 130,
      render: (_: unknown, ep: Episode) => formatEpisodeDate(ep.published_at ?? ep.created_at),
    },
    {
      title: 'Acciones',
      key: 'actions',
      width: 250,
      render: (_: unknown, ep: Episode) => (
        <Space size="small">
          <Button
            size="small"
            aria-label={`Editar ${ep.title}`}
            onClick={() => navigate(`/admin/series/${series.slug}/${ep.slug}`)}
          >
            Editar
          </Button>
          {ep.status === 'published' ? (
            <Button
              size="small"
              href={publicEpisodeUrl(series.slug, ep)}
              target="_blank"
              rel="noreferrer"
              aria-label={`Mostrar ${ep.title}`}
            >
              Mostrar
            </Button>
          ) : null}
          {ep.status === 'published' ? (
            <Button
              size="small"
              aria-label={`Borrador ${ep.title}`}
              loading={updateEpisode.isPending && updateEpisode.variables?.id === ep.id}
              onClick={() => void handleUnpublish(ep)}
            >
              Borrador
            </Button>
          ) : (
            <Button
              size="small"
              aria-label={`Publicar ${ep.title}`}
              loading={publishEpisode.isPending && publishEpisode.variables === ep.id}
              onClick={() => void handlePublishEpisode(ep.id)}
            >
              Publicar
            </Button>
          )}
        </Space>
      ),
    },
  ];

  const tabItems = [
    {
      key: 'general',
      label: 'General',
      children: (
        <Form<SeriesGeneralForm> form={generalForm} layout="vertical" style={{ maxWidth: 720 }}>
          <Form.Item
            label="Slug"
            name="slug"
            rules={[{ required: true, message: 'El slug es obligatorio' }]}
            extra="Identificador en la URL: /admin/series/<slug> y /<slug>/ en el sitio público. Al cambiarlo se actualiza la dirección."
          >
            <Input aria-label="Slug de la serie" />
          </Form.Item>
          <Form.Item label="Título" name="title" rules={[{ required: true, message: 'El título es obligatorio' }]}>
            <Input />
          </Form.Item>
          <Form.Item label="Descripción" name="description">
            <TextArea rows={4} />
          </Form.Item>
          <Form.Item label="Estado" name="status" rules={[{ required: true, message: 'El estado es obligatorio' }]}>
            <Select
              options={(Object.keys(SERIES_STATUS_LABELS) as SeriesStatus[]).map((value) => ({
                value,
                label: SERIES_STATUS_LABELS[value],
              }))}
            />
          </Form.Item>
          <Form.Item label="Orden (sort_order)" name="sort_order" extra="Valor informativo; el reordenado global se gestiona desde el listado de series.">
            <InputNumber min={0} style={{ width: isMobile ? '100%' : 200 }} />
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
                  ...(generalForm.getFieldValue('template') &&
                  !templates.some((t) => t.selectable_series === true && t.name === generalForm.getFieldValue('template'))
                    ? [{ value: generalForm.getFieldValue('template'), label: `${generalForm.getFieldValue('template')} (guardada)` }]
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
                  ...(generalForm.getFieldValue('episode_template') &&
                  !templates.some((t) => t.selectable === true && t.name === generalForm.getFieldValue('episode_template'))
                    ? [{ value: generalForm.getFieldValue('episode_template'), label: `${generalForm.getFieldValue('episode_template')} (guardada)` }]
                    : []),
                ]}
              />
            </Form.Item>
          </FormField>
          <Button type="primary" onClick={() => void handleSaveGeneral()} loading={updateSeries.isPending}>
            Guardar cambios
          </Button>
        </Form>
      ),
    },
    {
      key: 'intro',
      label: 'Intro',
      children: (
        <Space direction="vertical" size="middle" style={{ display: 'flex', width: '100%' }}>
          <Text type="secondary">Contenido introductorio de la serie (Markdown).</Text>
          <MarkdownEditor
            value={introMd}
            onChange={(next) => {
              setIntroMd(next);
              setIntroDirty(true);
            }}
            placeholder="Escribe la introducción de la serie..."
            siteUrl={siteUrl}
          />
          <div>
            <Button type="primary" onClick={() => void handleSaveIntro()} loading={updateSeries.isPending} disabled={!introDirty}>
              Guardar introducción
            </Button>
          </div>
        </Space>
      ),
    },
    {
      key: 'episodes',
      label: 'Episodios',
      children: (
        <Space direction="vertical" size="middle" style={{ display: 'flex', width: '100%' }}>
          <div style={{ display: 'flex', justifyContent: 'space-between', gap: 12, flexWrap: 'wrap' }}>
            <Text strong>Episodios de la serie</Text>
            <Button type="primary" onClick={openCreateEpisode}>
              Añadir episodio
            </Button>
          </div>

          {episodesError ? (
            <Alert
              type="error"
              showIcon
              message="Error al cargar episodios"
              description={episodesError instanceof Error ? episodesError.message : String(episodesError)}
            />
          ) : null}

          <Space wrap style={{ width: '100%' }}>
            <Input.Search
              placeholder="Buscar por título"
              aria-label="Buscar episodio por título"
              allowClear
              style={{ width: isMobile ? '100%' : 220 }}
              onSearch={(value: string) => {
                setEpQ(value.trim());
                setEpPage(1);
              }}
            />
            <Select
              aria-label="Filtrar episodios por temporada"
              placeholder="Temporada"
              allowClear
              style={{ width: isMobile ? '100%' : 140 }}
              options={seasonOptions}
              onChange={(value?: number) => {
                setEpSeason(value);
                setEpPage(1);
              }}
            />
            <Select
              aria-label="Filtrar episodios por estado"
              placeholder="Estado"
              allowClear
              style={{ width: isMobile ? '100%' : 140 }}
              options={EPISODE_STATUS_OPTIONS}
              onChange={(value?: string) => {
                setEpStatus(value);
                setEpPage(1);
              }}
            />
            <Select
              aria-label="Ordenar episodios por"
              style={{ width: isMobile ? '100%' : 170 }}
              value={epSort}
              options={EPISODE_SORT_OPTIONS}
              onChange={(value: EpisodeSortField) => {
                setEpSort(value);
                setEpPage(1);
              }}
            />
            <Select
              aria-label="Dirección del orden de episodios"
              style={{ width: isMobile ? '100%' : 110 }}
              value={epOrder}
              options={[
                { value: 'desc', label: 'Desc' },
                { value: 'asc', label: 'Asc' },
              ]}
              onChange={(value: string) => {
                setEpOrder(value as 'asc' | 'desc');
                setEpPage(1);
              }}
            />
          </Space>

          <Table<Episode>
            rowKey="id"
            columns={episodeColumns}
            dataSource={episodes}
            loading={episodesLoading}
            pagination={false}
            size={isMobile ? 'small' : 'middle'}
            scroll={isMobile ? { x: 760 } : undefined}
          />

          <Pagination
            current={epPage}
            pageSize={epPageSize}
            total={epTotal}
            showSizeChanger={!isMobile}
            size={isMobile ? 'small' : undefined}
            onChange={(p: number, ps: number) => {
              setEpPage(p);
              setEpPageSize(ps);
            }}
          />
        </Space>
      ),
    },
    {
      key: 'seo',
      label: 'SEO',
      children: (
        <Space direction="vertical" size="middle" style={{ display: 'flex', width: '100%', maxWidth: 720 }}>
          <Form layout="vertical">
            <Form.Item label="Título SEO">
              <Input
                aria-label="Título SEO"
                value={seoTitle}
                onChange={(e) => {
                  setSeoTitle(e.target.value);
                  setSeoDirty(true);
                }}
                placeholder="(auto-generado si se deja vacío)"
              />
            </Form.Item>
            <Form.Item label="Descripción SEO">
              <TextArea
                aria-label="Descripción SEO"
                value={seoDescription}
                onChange={(e) => {
                  setSeoDescription(e.target.value);
                  setSeoDirty(true);
                }}
                rows={3}
                placeholder="(auto-generada si se deja vacío)"
              />
            </Form.Item>
          </Form>
          <div>
            <Button type="primary" onClick={() => void handleSaveSeo()} loading={updateSeries.isPending} disabled={!seoDirty}>
              Guardar SEO
            </Button>
          </div>
        </Space>
      ),
    },
  ];

  return (
    <div>
      <PageHeader title={series.title} />

      <Tabs
        defaultActiveKey="general"
        items={tabItems}
        tabBarGutter={isMobile ? 12 : 24}
        tabBarStyle={{ whiteSpace: 'nowrap' }}
      />

      {isMobile ? (
        <Drawer
          title="Nuevo episodio"
          open={episodeFormOpen}
          onClose={closeEpisodeForm}
          placement="right"
          width="100%"
          extra={
            <Space>
              <Button onClick={closeEpisodeForm}>Cancelar</Button>
              <Button type="primary" onClick={() => void handleCreateEpisode()} loading={createEpisode.isPending}>
                Crear
              </Button>
            </Space>
          }
        >
          {episodeFormNode}
        </Drawer>
      ) : (
        <Modal
          title="Nuevo episodio"
          open={episodeFormOpen}
          onCancel={closeEpisodeForm}
          onOk={() => void handleCreateEpisode()}
          confirmLoading={createEpisode.isPending}
          okText="Crear"
          cancelText="Cancelar"
          width={860}
          destroyOnClose
        >
          {episodeFormNode}
        </Modal>
      )}
    </div>
  );
}
