import type { SeriesStatus, SeriesType } from '../types/content';

/** Etiquetas de tipo de serie (esquema: post | podcast | show). */
export const SERIES_TYPE_LABELS: Record<SeriesType, string> = {
  post: 'Artículos',
  podcast: 'Podcast',
  show: 'Vídeo',
};

/** Etiquetas de estado de serie (esquema: draft | published | archived). */
export const SERIES_STATUS_LABELS: Record<SeriesStatus, string> = {
  draft: 'Borrador',
  published: 'Publicado',
  archived: 'Archivado',
};

/** Colores de tag AntD por estado de serie. */
export const SERIES_STATUS_COLORS: Record<SeriesStatus, string> = {
  draft: 'default',
  published: 'green',
  archived: 'orange',
};

/** Opciones de filtro por tipo (con "Todos" delante). */
export const SERIES_TYPE_FILTER_OPTIONS: { value: string; label: string }[] = [
  { value: '', label: 'Todos los tipos' },
  ...(Object.keys(SERIES_TYPE_LABELS) as SeriesType[]).map((value) => ({
    value,
    label: SERIES_TYPE_LABELS[value],
  })),
];

/** Opciones de filtro por estado (con "Todos" delante). */
export const SERIES_STATUS_FILTER_OPTIONS: { value: string; label: string }[] = [
  { value: '', label: 'Todos los estados' },
  ...(Object.keys(SERIES_STATUS_LABELS) as SeriesStatus[]).map((value) => ({
    value,
    label: SERIES_STATUS_LABELS[value],
  })),
];