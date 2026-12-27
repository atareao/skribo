import { useMemo, useState } from 'react';
import type { HTMLAttributes } from 'react';
import { Collapse, Empty, Table, Tag, Typography, Button, Space } from 'antd';
import type { TableColumnsType } from 'antd';
import { HolderOutlined } from '@ant-design/icons';
import { DndContext, PointerSensor, closestCenter, useSensor, useSensors } from '@dnd-kit/core';
import type { DragEndEvent } from '@dnd-kit/core';
import {
  SortableContext,
  arrayMove,
  useSortable,
  verticalListSortingStrategy,
} from '@dnd-kit/sortable';
import { CSS } from '@dnd-kit/utilities';
import type { Episode, EpisodeStatus } from '../types/content';

const { Text } = Typography;

export interface SeasonEpisodeTableProps {
  /** Episodios a mostrar (de una o varias temporadas). */
  episodes: Episode[];
  /**
   * Callback al reordenar dentro de una temporada.
   * Recibe los IDs de esa temporada en el nuevo orden.
   * El padre construye el payload `{ episode_orders: [{id, sort_order}] }`.
   */
  onReorder?: (orderedIds: number[]) => void;
  onEdit?: (id: number) => void;
  /** Acción Publicar por fila (#120); si se omite, no se muestra el botón. */
  onPublish?: (id: number) => void;
  /** Id del episodio con publicación en curso (muestra loading en su fila). */
  publishingId?: number;
  loading?: boolean;
  /** Deshabilita drag-and-drop (p. ej. mientras se guarda). */
  reorderDisabled?: boolean;
}

interface RowProps extends HTMLAttributes<HTMLTableRowElement> {
  'data-row-key'?: string;
}

function SortableRow(props: RowProps) {
  const id = String(props['data-row-key'] ?? '');
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({
    id,
  });

  const style: React.CSSProperties = {
    ...props.style,
    transform: CSS.Transform.toString(transform),
    transition,
    ...(isDragging ? { position: 'relative', zIndex: 2, background: '#fafafa' } : {}),
  };

  return (
    <tr
      {...props}
      ref={setNodeRef}
      style={style}
      {...attributes}
      {...listeners}
    />
  );
}

const STATUS_META: Record<EpisodeStatus, { color: string; label: string }> = {
  draft: { color: 'default', label: 'Borrador' },
  published: { color: 'green', label: 'Publicado' },
  archived: { color: 'orange', label: 'Archivado' },
  scheduled: { color: 'blue', label: 'Programado' },
};

function statusTag(status: EpisodeStatus) {
  const meta = STATUS_META[status] ?? { color: 'default', label: status };
  return <Tag color={meta.color}>{meta.label}</Tag>;
}

function formatDate(value?: string | null): string {
  if (!value) return '—';
  const d = new Date(value);
  if (Number.isNaN(d.getTime())) return value;
  return d.toLocaleDateString('es-ES', { year: 'numeric', month: '2-digit', day: '2-digit' });
}

function sortEpisodes(items: Episode[]): Episode[] {
  return [...items].sort((a, b) => {
    const so = (a.sort_order ?? 0) - (b.sort_order ?? 0);
    if (so !== 0) return so;
    if (a.number !== b.number) return a.number - b.number;
    return a.id - b.id;
  });
}

interface SeasonGroup {
  season: number;
  episodes: Episode[];
}

function groupBySeason(episodes: Episode[]): SeasonGroup[] {
  const map = new Map<number, Episode[]>();
  for (const ep of episodes) {
    const season = ep.season ?? 1;
    const list = map.get(season);
    if (list) {
      list.push(ep);
    } else {
      map.set(season, [ep]);
    }
  }
  return Array.from(map.entries())
    .sort((a, b) => a[0] - b[0])
    .map(([season, items]) => ({ season, episodes: sortEpisodes(items) }));
}

function SeasonTable({
  episodes,
  onReorder,
  onEdit,
  onPublish,
  publishingId,
  loading,
  reorderDisabled,
}: {
  episodes: Episode[];
  onReorder?: (orderedIds: number[]) => void;
  onEdit?: (id: number) => void;
  onPublish?: (id: number) => void;
  publishingId?: number;
  loading?: boolean;
  reorderDisabled?: boolean;
}) {
  // Estado local para feedback optimista durante el drag.
  const [localOrder, setLocalOrder] = useState<number[] | null>(null);

  const orderedEpisodes = useMemo(() => {
    const sorted = sortEpisodes(episodes);
    if (!localOrder) return sorted;
    const byId = new Map(sorted.map((e) => [e.id, e]));
    const ordered = localOrder
      .map((id) => byId.get(id))
      .filter((e): e is Episode => e !== undefined);
    // Si hay episodios nuevos no presentes en localOrder, los añadimos al final.
    for (const ep of sorted) {
      if (!localOrder.includes(ep.id)) ordered.push(ep);
    }
    return ordered;
  }, [episodes, localOrder]);

  // Resetea el orden local cuando cambian los ids reales (p. ej. tras refetch).
  const episodeKey = episodes.map((e) => e.id).join(',');
  const [lastKey, setLastKey] = useState(episodeKey);
  if (episodeKey !== lastKey) {
    setLastKey(episodeKey);
    setLocalOrder(null);
  }

  const sensors = useSensors(
    useSensor(PointerSensor, {
      activationConstraint: { distance: 4 },
    }),
  );

  const canDrag = !reorderDisabled && !loading && Boolean(onReorder) && orderedEpisodes.length > 1;

  const handleDragEnd = (event: DragEndEvent) => {
    const { active, over } = event;
    if (!over || active.id === over.id) return;
    const ids = orderedEpisodes.map((e) => e.id);
    const oldIndex = ids.indexOf(Number(active.id));
    const newIndex = ids.indexOf(Number(over.id));
    if (oldIndex < 0 || newIndex < 0) return;
    const next = arrayMove(ids, oldIndex, newIndex);
    setLocalOrder(next);
    onReorder?.(next);
  };

  const columns: TableColumnsType<Episode> = [
    {
      key: 'drag',
      title: '',
      width: 44,
      render: () =>
        canDrag ? (
          <Text type="secondary" aria-label="Arrastrar para reordenar" style={{ cursor: 'grab' }}>
            <HolderOutlined />
          </Text>
        ) : null,
    },
    {
      key: 'number',
      title: 'N.º',
      dataIndex: 'number',
      width: 72,
      render: (n: number) => <Text>{n}</Text>,
    },
    {
      key: 'title',
      title: 'Título',
      dataIndex: 'title',
      ellipsis: true,
      render: (title: string) => <Text>{title}</Text>,
    },
    {
      key: 'status',
      title: 'Estado',
      dataIndex: 'status',
      width: 130,
      render: (status: EpisodeStatus) => statusTag(status),
    },
    {
      key: 'published_at',
      title: 'Fecha',
      width: 120,
      render: (_: unknown, record: Episode) => (
        <Text type="secondary">{formatDate(record.published_at ?? record.created_at)}</Text>
      ),
    },
    {
      key: 'actions',
      title: 'Acciones',
      width: 180,
      render: (_: unknown, record: Episode) => (
        <Space size="small">
          {onPublish && record.status !== 'published' ? (
            <Button
              size="small"
              type="link"
              aria-label={`Publicar ${record.title}`}
              loading={publishingId === record.id}
              onClick={() => void onPublish(record.id)}
            >
              Publicar
            </Button>
          ) : null}
          <Button size="small" type="link" onClick={() => void onEdit?.(record.id)}>
            Editar
          </Button>
        </Space>
      ),
    },
  ];

  const table = (
    <Table<Episode>
      size="small"
      rowKey={(record) => String(record.id)}
      columns={columns}
      dataSource={orderedEpisodes}
      pagination={false}
      loading={loading}
      scroll={{ x: 'max-content' }}
      locale={{ emptyText: 'Sin episodios en esta temporada' }}
      components={
        canDrag
          ? {
              body: {
                row: SortableRow,
              },
            }
          : undefined
      }
    />
  );

  if (!canDrag) {
    return table;
  }

  return (
    <DndContext sensors={sensors} collisionDetection={closestCenter} onDragEnd={handleDragEnd}>
      <SortableContext
        items={orderedEpisodes.map((e) => String(e.id))}
        strategy={verticalListSortingStrategy}
      >
        {table}
      </SortableContext>
    </DndContext>
  );
}

/**
 * Tabla de episodios agrupada por temporada (secciones colapsables).
 *
 * - Columnas: número, título, estado, fecha.
 * - Reorden por drag-drop dentro de la temporada (dnd-kit). Emite
 *   `onReorder(orderedIds)` con los IDs de la temporada en el nuevo orden;
 *   el padre construye el payload `{ episode_orders: [{id, sort_order}] }`.
 * - Virtualización: NO se aplica la prop `virtual` de AntD Table porque
 *   es incompatible con la composición de secciones agrupadas por temporada
 *   + filas DnD (componentes de fila custom). Para >100 episodios se
 *   mantiene la agrupación y el DnD (requisito funcional prioritario); si
 *   se necesitara virtualización real, habría que pasar a una lista plana
 *   virtualizada sin DnD o a una estrategia de ventana manual.
 */
export default function SeasonEpisodeTable({
  episodes,
  onReorder,
  onEdit,
  onPublish,
  publishingId,
  loading = false,
  reorderDisabled = false,
}: SeasonEpisodeTableProps) {
  const groups = useMemo(() => groupBySeason(episodes), [episodes]);

  if (!loading && episodes.length === 0) {
    return <Empty description="No hay episodios" />;
  }

  const defaultActive = groups.map((g) => String(g.season));

  return (
    <Collapse
      items={groups.map((group) => ({
        key: String(group.season),
        label: `Temporada ${group.season} (${group.episodes.length})`,
        children: (
          <SeasonTable
            episodes={group.episodes}
            onReorder={onReorder}
            onEdit={onEdit}
            onPublish={onPublish}
            publishingId={publishingId}
            loading={loading}
            reorderDisabled={reorderDisabled}
          />
        ),
      }))}
      defaultActiveKey={defaultActive}
    />
  );
}
