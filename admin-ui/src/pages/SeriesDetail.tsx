import { useCallback, useEffect, useMemo, useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import {
  Alert,
  Button,
  Drawer,
  Empty,
  Form,
  Input,
  InputNumber,
  Modal,
  Pagination,
  Popconfirm,
  Select,
  Space,
  Tabs,
  Typography,
  message,
} from 'antd';
import PageHeader from '../components/PageHeader.tsx';
import MarkdownEditor from '../components/MarkdownEditor.tsx';
import SeasonEpisodeTable from '../components/SeasonEpisodeTable';
import EpisodeMetaForm from '../components/EpisodeMetaForm';
import type { EpisodeMetaValue } from '../components/EpisodeMetaForm';
import CommentThread from '../components/CommentThread';
import type { CommentAction } from '../components/CommentThread';
import FormField from '../components/FormField.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { useSeriesDetail, useUpdateSeries, useDeleteSeries } from '../hooks/useSeries';
import { useEpisodes, useCreateEpisode, usePublishEpisode, useReorderEpisodes } from '../hooks/useEpisodes';
import { useComments, useApproveComment, useSpamComment, useReplyComment, useDeleteComment } from '../hooks/useComments';
import type { NewEpisodePayload, NewSeriesPayload, SeriesStatus } from '../types/content';
import {
  SERIES_STATUS_LABELS,
  SERIES_TYPE_LABELS,
} from '../utils/series-labels.ts';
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

/** URL pública de una serie; en dev Vite apunta al backend (mismo patrón que SeriesList). */
function publicSeriesUrl(slug: string): string {
  const path = `/${slug}/`;
  return import.meta.env.DEV ? `http://127.0.0.1:8080${path}` : path;
}

interface SeriesGeneralForm {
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
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const isMobile = useIsMobile();

  const { data: series, isLoading, error } = useSeriesDetail(id);
  const updateSeries = useUpdateSeries();
  const deleteSeries = useDeleteSeries();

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

  // Reorder drag-drop solo tiene sentido sin filtros/orden y en la página 1:
  // dnd-kit no puede mover episodios entre páginas (#120).
  const reorderEnabled = epPage === 1 && !epSeason && !epStatus && !epQ;

  const createEpisode = useCreateEpisode(seriesIdNum ?? 0);
  const publishEpisode = usePublishEpisode();
  const reorderEpisodes = useReorderEpisodes();

  const [generalForm] = Form.useForm<SeriesGeneralForm>();
  const [introMd, setIntroMd] = useState('');
  const [introDirty, setIntroDirty] = useState(false);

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

  // Comentarios: seleccionar episodio (el endpoint filtra por episode_id)
  const [selectedCommentEpisodeId, setSelectedCommentEpisodeId] = useState<number | undefined>(undefined);

  useEffect(() => {
    if (series) {
      generalForm.setFieldsValue({
        title: series.title,
        description: series.description ?? '',
        status: series.status,
        sort_order: series.sort_order ?? 0,
        template: series.template ?? 'series.html',
        episode_template: series.episode_template ?? null,
      });
      setIntroMd(series.intro_content_md ?? '');
      setIntroDirty(false);
    }
  }, [series, generalForm]);

  useEffect(() => {
    if (!selectedCommentEpisodeId && episodes.length > 0) {
      setSelectedCommentEpisodeId(episodes[0].id);
    }
  }, [episodes, selectedCommentEpisodeId]);

  const { data: commentsData, isLoading: commentsLoading, error: commentsError } = useComments(
    selectedCommentEpisodeId
      ? { episode_id: selectedCommentEpisodeId, page: 1, per_page: 100 }
      : { page: 1, per_page: 100 },
  );
  const comments = commentsData?.items ?? [];

  const approveComment = useApproveComment();
  const spamComment = useSpamComment();
  const replyComment = useReplyComment();
  const deleteComment = useDeleteComment();
  const [commentActionId, setCommentActionId] = useState<number | null>(null);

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
      const payload = toSeriesPayload(series, {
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
    } catch (err) {
      if (err && typeof err === 'object' && 'errorFields' in err) return;
      message.error(err instanceof Error ? err.message : 'Error al guardar la serie');
    }
  }, [series, generalForm, updateSeries]);

  const handleDelete = useCallback(async () => {
    if (!series) return;
    try {
      await deleteSeries.mutateAsync(String(series.id));
      message.success('Serie borrada');
      navigate('/admin/series');
    } catch (err) {
      message.error(err instanceof Error ? err.message : 'Error al borrar la serie');
    }
  }, [series, deleteSeries, navigate]);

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

  const handleReorder = useCallback(
    (orderedIds: number[]) => {
      reorderEpisodes.mutate(
        { episode_orders: orderedIds.map((episodeId, index) => ({ id: episodeId, sort_order: index + 1 })) },
        {
          onError: (err) => {
            message.error(err instanceof Error ? err.message : 'Error al reordenar episodios');
          },
        },
      );
    },
    [reorderEpisodes],
  );

  const handleCommentAction = useCallback(
    async (action: CommentAction, commentId: number, payload?: { content_md: string }) => {
      setCommentActionId(commentId);
      try {
        if (action === 'approve') {
          await approveComment.mutateAsync(commentId);
          message.success('Comentario aprobado');
        } else if (action === 'spam') {
          await spamComment.mutateAsync(commentId);
          message.success('Comentario marcado como spam');
        } else if (action === 'delete') {
          await deleteComment.mutateAsync(commentId);
          message.success('Comentario borrado');
        } else if (action === 'reply') {
          await replyComment.mutateAsync({ id: commentId, payload: { content_md: payload?.content_md ?? '' } });
          message.success('Respuesta enviada');
        }
      } catch (err) {
        message.error(err instanceof Error ? err.message : 'Error al ejecutar la acción');
      } finally {
        setCommentActionId(null);
      }
    },
    [approveComment, spamComment, deleteComment, replyComment],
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
        />
      </Form.Item>
      <Form.Item label="Metadatos del episodio">
        <EpisodeMetaForm seriesType={series.type} value={episodeMeta} onChange={setEpisodeMeta} />
      </Form.Item>
    </Form>
  );

  const episodesBySeasonNote = (
    <Text type="secondary" style={{ display: 'block', marginBottom: 12 }}>
      Arrastra las filas para reordenar episodios dentro de una temporada. El orden se guarda automáticamente.
    </Text>
  );

  const tabItems = [
    {
      key: 'general',
      label: 'General',
      children: (
        <Form<SeriesGeneralForm> form={generalForm} layout="vertical" style={{ maxWidth: 720 }}>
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

          {episodesBySeasonNote}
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

          <SeasonEpisodeTable
            episodes={episodes}
            onReorder={reorderEnabled ? handleReorder : undefined}
            onEdit={(episodeId) => navigate(`/admin/episodes/${episodeId}`)}
            onPublish={(episodeId) => void handlePublishEpisode(episodeId)}
            publishingId={
              publishEpisode.isPending && typeof publishEpisode.variables === 'number'
                ? publishEpisode.variables
                : undefined
            }
            loading={episodesLoading}
            reorderDisabled={reorderEpisodes.isPending || !reorderEnabled}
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
          <Alert
            type="info"
            showIcon
            message="Los campos SEO de la serie son de solo lectura y se generan automáticamente."
          />
          <Form layout="vertical">
            <Form.Item label="Título SEO">
              <Input value={series.seo_title ?? ''} readOnly placeholder="(auto-generado)" />
            </Form.Item>
            <Form.Item label="Descripción SEO">
              <TextArea value={series.seo_description ?? ''} readOnly rows={3} placeholder="(auto-generada)" />
            </Form.Item>
          </Form>
        </Space>
      ),
    },
    {
      key: 'comments',
      label: 'Comentarios',
      children: (
        <Space direction="vertical" size="middle" style={{ display: 'flex', width: '100%' }}>
          <Alert
            type="info"
            showIcon
            message="Comentarios por episodio"
            description="El endpoint de comentarios filtra por episode_id. Selecciona un episodio para ver y moderar su hilo de comentarios."
          />
          {episodes.length === 0 ? (
            <Empty description="Esta serie no tiene episodios" />
          ) : (
            <>
              <div>
                <Text strong style={{ display: 'block', marginBottom: 4 }}>Episodio</Text>
                <Select<number>
                  style={{ width: '100%', maxWidth: 480 }}
                  value={selectedCommentEpisodeId}
                  onChange={(v) => setSelectedCommentEpisodeId(v)}
                  options={episodes.map((ep) => ({
                    value: ep.id,
                    label: `T${ep.season} · E${ep.number} — ${ep.title}`,
                  }))}
                  placeholder="Selecciona un episodio"
                />
              </div>

              {commentsError ? (
                <Alert
                  type="error"
                  showIcon
                  message="Error al cargar comentarios"
                  description={commentsError instanceof Error ? commentsError.message : String(commentsError)}
                />
              ) : null}

              {commentsLoading ? (
                <Text type="secondary">Cargando comentarios...</Text>
              ) : (
                <CommentThread
                  comments={comments}
                  onAction={(action, commentId, payload) => void handleCommentAction(action, commentId, payload)}
                  actionLoadingId={commentActionId}
                />
              )}
            </>
          )}
        </Space>
      ),
    },
  ];

  return (
    <div>
      <PageHeader
        title={series.title}
        description={`Serie (${SERIES_TYPE_LABELS[series.type] ?? series.type}) · ${SERIES_STATUS_LABELS[series.status] ?? series.status}`}
        extra={
          <Space>
            {series.status === 'published' ? (
              <Button
                href={publicSeriesUrl(series.slug)}
                target="_blank"
                rel="noreferrer"
                aria-label="Mostrar"
              >
                Mostrar
              </Button>
            ) : null}
            <Popconfirm
              title="¿Borrar esta serie?"
              description="Esta acción no se puede deshacer."
              okText="Borrar"
              cancelText="Cancelar"
              okButtonProps={{ danger: true }}
              onConfirm={() => void handleDelete()}
            >
              <Button danger aria-label="Borrar" loading={deleteSeries.isPending}>
                Borrar
              </Button>
            </Popconfirm>
          </Space>
        }
      />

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
