import { useCallback, useMemo } from 'react';
import { useSearchParams, useNavigate } from 'react-router-dom';
import {
  Alert,
  Button,
  Collapse,
  Empty,
  Select,
  Space,
  Tag,
  Typography,
  message,
} from 'antd';
import PageHeader from '../components/PageHeader.tsx';
import SeasonEpisodeTable from '../components/SeasonEpisodeTable';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { useSeries } from '../hooks/useSeries';
import { useEpisodes, usePublishEpisode, useReorderEpisodes } from '../hooks/useEpisodes';
import type { Episode } from '../types/content';
import { SERIES_TYPE_LABELS } from '../utils/series-labels.ts';

const { Text } = Typography;

const TYPE_LABELS = SERIES_TYPE_LABELS;

const STATUS_LABELS: Record<string, string> = {
  draft: 'Borrador',
  published: 'Publicado',
  archived: 'Archivado',
  scheduled: 'Programado',
};

function statusColor(status: string): string {
  if (status === 'published') return 'green';
  if (status === 'scheduled') return 'blue';
  if (status === 'archived') return 'orange';
  return 'default';
}

export function EpisodesList() {
  const isMobile = useIsMobile();
  const [searchParams, setSearchParams] = useSearchParams();

  const rawSeries = searchParams.get('series');
  const parsedSeriesId = rawSeries ? Number(rawSeries) : NaN;
  const seriesId = Number.isFinite(parsedSeriesId) && parsedSeriesId > 0 ? parsedSeriesId : undefined;

  const {
    data: seriesData,
    isLoading: seriesLoading,
    error: seriesError,
  } = useSeries({ limit: 200, offset: 0 });

// react-query (useSeries) devuelve `data` reference-stable entre renders, así
// que el memo evita recrear el array `[]` en cada render y estabiliza las
// dependencias de abajo (#97).
  const seriesItems = useMemo(() => seriesData?.items ?? [], [seriesData]);

  const selectedSeries = useMemo(
    () => seriesItems.find((s) => s.id === seriesId),
    [seriesItems, seriesId],
  );

  const {
    data: episodesData,
    isLoading: episodesLoading,
    error: episodesError,
  } = useEpisodes(seriesId, { limit: 200, offset: 0 });

  const episodes = episodesData?.items ?? [];

  const publishEpisode = usePublishEpisode();
  const reorderEpisodes = useReorderEpisodes();

  const handleSeriesChange = useCallback(
    (value: number | undefined) => {
      if (value === undefined) {
        setSearchParams({}, { replace: true });
      } else {
        setSearchParams({ series: String(value) }, { replace: true });
      }
    },
    [setSearchParams],
  );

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

  const navigate = useNavigate();
  const handleEdit = useCallback((id: number) => {
    const ep = (episodesData?.items ?? []).find((e) => e.id === id);
    if (!ep || !selectedSeries) return;
    navigate(`/admin/series/${selectedSeries.slug}/${ep.slug}`);
  }, [navigate, episodesData, selectedSeries]);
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

  const seriesOptions = seriesItems.map((s) => ({
    value: s.id,
    label: `${s.title} (${TYPE_LABELS[s.type] ?? s.type})`,
  }));

  return (
    <div>
      <PageHeader
        title="Episodios"
        description="Selecciona una serie para ver y gestionar sus episodios."
      />

      <Space direction="vertical" size="middle" style={{ display: 'flex', width: '100%' }}>
        <div style={{ maxWidth: 520, width: '100%' }}>
          <Text strong style={{ display: 'block', marginBottom: 4 }}>
            Serie
          </Text>
          <Select<number>
            style={{ width: '100%' }}
            placeholder="Selecciona una serie"
            value={seriesId}
            onChange={handleSeriesChange}
            options={seriesOptions}
            loading={seriesLoading}
            allowClear
            showSearch
            optionFilterProp="label"
            notFoundContent={seriesLoading ? 'Cargando series...' : 'No hay series'}
          />
        </div>

        {seriesError ? (
          <Alert
            type="error"
            showIcon
            message="Error al cargar las series"
            description={seriesError instanceof Error ? seriesError.message : String(seriesError)}
          />
        ) : null}

        {!seriesId ? (
          <Empty description="Selecciona una serie para ver sus episodios" />
        ) : (
          <>
            {selectedSeries ? (
              <Text type="secondary">
                Mostrando episodios de «{selectedSeries.title}».
              </Text>
            ) : null}

            {episodesError ? (
              <Alert
                type="error"
                showIcon
                message="Error al cargar episodios"
                description={episodesError instanceof Error ? episodesError.message : String(episodesError)}
              />
            ) : null}

            {!episodesError ? (
              <>
                <Text type="secondary" style={{ display: 'block' }}>
                  Arrastra las filas para reordenar episodios dentro de una temporada. El orden se guarda automáticamente.
                </Text>

                <div style={{ width: '100%', overflowX: isMobile ? 'auto' : undefined }}>
                  <SeasonEpisodeTable
                    episodes={episodes}
                    onReorder={handleReorder}
                    loading={episodesLoading}
                    reorderDisabled={reorderEpisodes.isPending}
                    onEdit={handleEdit}
                  />
                </div>

                {episodes.length > 0 ? (
                  <Collapse
                    items={[
                      {
                        key: 'publish',
                        label: 'Publicar episodios (acción inline)',
                        children: (
                          <Space direction="vertical" style={{ display: 'flex', width: '100%' }}>
                            {episodes.map((ep: Episode) => (
                              <div
                                key={ep.id}
                                style={{
                                  display: 'flex',
                                  justifyContent: 'space-between',
                                  alignItems: 'center',
                                  gap: 8,
                                  padding: '6px 0',
                                  borderBottom: '1px solid #f0f0f0',
                                  flexWrap: 'wrap',
                                }}
                              >
                                <Space size="small" wrap>
                                  <Text>
                                    T{ep.season} · {ep.number}. {ep.title}
                                  </Text>
                                  <Tag color={statusColor(ep.status)}>
                                    {STATUS_LABELS[ep.status] ?? ep.status}
                                  </Tag>
                                </Space>
                                <Button
                                  size="small"
                                  type="primary"
                                  disabled={ep.status === 'published'}
                                  loading={publishEpisode.isPending && publishEpisode.variables === ep.id}
                                  onClick={() => void handlePublishEpisode(ep.id)}
                                >
                                  {ep.status === 'published' ? 'Publicado' : 'Publicar'}
                                </Button>
                              </div>
                            ))}
                          </Space>
                        ),
                      },
                    ]}
                  />
                ) : null}
              </>
            ) : null}
          </>
        )}
      </Space>
    </div>
  );
}
