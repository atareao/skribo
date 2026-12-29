import type { Episode, EpisodeWithNeighbors, ListEpisodesResponse, NewEpisodePayload } from '../types/content';

export interface ListEpisodesParams {
  limit?: number;
  offset?: number;
  status?: string;
  season?: number;
  number?: number;
  q?: string;
  sort?: string;
  order?: string;
}

export async function listEpisodesBySeries(seriesId: number, params: ListEpisodesParams = {}): Promise<ListEpisodesResponse> {
  const search = new URLSearchParams();
  if (params.limit !== undefined) search.set('limit', String(params.limit));
  if (params.offset !== undefined) search.set('offset', String(params.offset));
  if (params.status !== undefined) search.set('status', params.status);
  if (params.season !== undefined) search.set('season', String(params.season));
  if (params.number !== undefined) search.set('number', String(params.number));
  if (params.q !== undefined && params.q !== '') search.set('q', params.q);
  if (params.sort !== undefined) search.set('sort', params.sort);
  if (params.order !== undefined) search.set('order', params.order);
  const qs = search.toString();
  const url = `/api/admin/series/${seriesId}/episodes${qs ? `?${qs}` : ''}`;

  const resp = await fetch(url, {
    method: 'GET',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || 'Error al listar episodios');
  }

  return resp.json() as Promise<ListEpisodesResponse>;
}

export async function createEpisode(seriesId: number, payload: { number?: number | null; season?: number | null; slug?: string | null; title: string; content_md: string; content_html?: string | null; excerpt?: string | null; seo_title?: string | null; seo_description?: string | null; seo_json_ld?: string | null; status?: string | null; published_at?: string | null; meta?: Record<string, unknown> | null; template?: string | null }): Promise<Episode> {
  const resp = await fetch(`/api/admin/series/${seriesId}/episodes`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || 'Error al crear episodio');
  }

  return resp.json() as Promise<Episode>;
}

export async function getEpisode(id: number): Promise<Episode> {
  const resp = await fetch(`/api/admin/episodes/${id}`, {
    method: 'GET',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || 'Error al obtener episodio');
  }

  return resp.json() as Promise<Episode>;
}

export async function getEpisodeBySlugs(seriesSlug: string, episodeSlug: string): Promise<EpisodeWithNeighbors> {
  const resp = await fetch(`/api/admin/episodes/by-slug/${encodeURIComponent(seriesSlug)}/${encodeURIComponent(episodeSlug)}`, {
    method: 'GET',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || 'Error al obtener episodio');
  }

  return resp.json() as Promise<EpisodeWithNeighbors>;
}

export async function publishEpisode(id: number): Promise<Episode> {
  const resp = await fetch(`/api/admin/episodes/${id}/publish`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify({ published_at: 'now' }),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || 'Error al publicar episodio');
  }

  return resp.json() as Promise<Episode>;
}

export async function reorderEpisodes(payload: { episode_orders: { id: number; sort_order: number }[] }): Promise<{ ok: boolean }> {
  const resp = await fetch('/api/admin/episodes/reorder', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || 'Error al reordenar episodios');
  }

  return resp.json() as Promise<{ ok: boolean }>;
}

export async function updateEpisode(id: number, payload: NewEpisodePayload): Promise<Episode> {
  const resp = await fetch(`/api/admin/episodes/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || 'Error al actualizar episodio');
  }

  return resp.json() as Promise<Episode>;
}

export async function deleteEpisode(id: number): Promise<{ ok: boolean }> {
  const resp = await fetch(`/api/admin/episodes/${id}`, {
    method: 'DELETE',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || 'Error al eliminar episodio');
  }

  return resp.json() as Promise<{ ok: boolean }>;
}
