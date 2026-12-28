import type { Series, ListSeriesResponse } from '../types/content';

export interface ReorderSeriesResponse {
  ok: boolean;
  items: Series[];
  total: number;
  limit: number;
  offset: number;
}

export async function listSeries(params: { limit?: number; offset?: number; type?: string; status?: string; q?: string } = {}): Promise<ListSeriesResponse> {
  const search = new URLSearchParams();
  if (params.limit !== undefined) search.set('limit', String(params.limit));
  if (params.offset !== undefined) search.set('offset', String(params.offset));
  if (params.type !== undefined) search.set('type', params.type);
  if (params.status !== undefined) search.set('status', params.status);
  if (params.q !== undefined && params.q !== '') search.set('q', params.q);
  const qs = search.toString();
  const url = `/api/admin/series${qs ? `?${qs}` : ''}`;

  const resp = await fetch(url, {
    method: 'GET',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const raw = await resp.text();
    throw new Error(raw || 'Error al listar series');
  }

  return resp.json() as Promise<ListSeriesResponse>;
}

export async function createSeries(payload: { slug: string; type: string; title: string; description?: string | null; description_html?: string | null; cover_image?: string | null; seo_title?: string | null; seo_description?: string | null; seo_json_ld?: string | null; intro_content_md?: string | null; intro_content_html?: string | null; allow_comments_on_intro?: boolean; default_season?: number; template?: string | null; episode_template?: string | null; status: string }): Promise<Series> {
  const resp = await fetch('/api/admin/series', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const raw = await resp.text();
    throw new Error(raw || 'Error al crear series');
  }

  return resp.json() as Promise<Series>;
}

export async function getSeries(id: string): Promise<Series> {
  const resp = await fetch(`/api/admin/series/${id}`, {
    method: 'GET',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const raw = await resp.text();
    throw new Error(raw || 'Error al obtener serie');
  }

  return resp.json() as Promise<Series>;
}

export async function getSeriesBySlug(slug: string): Promise<Series> {
  const resp = await fetch(`/api/admin/series/by-slug/${encodeURIComponent(slug)}`, {
    method: 'GET',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const raw = await resp.text();
    throw new Error(raw || 'Error al obtener serie');
  }

  return resp.json() as Promise<Series>;
}

export async function updateSeries(id: string, payload: { slug: string; type: string; title: string; description?: string | null; description_html?: string | null; cover_image?: string | null; seo_title?: string | null; seo_description?: string | null; seo_json_ld?: string | null; intro_content_md?: string | null; intro_content_html?: string | null; allow_comments_on_intro?: boolean; default_season?: number; template?: string | null; episode_template?: string | null; status: string }): Promise<Series> {
  const resp = await fetch(`/api/admin/series/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const raw = await resp.text();
    throw new Error(raw || 'Error al actualizar serie');
  }

  return resp.json() as Promise<Series>;
}

export async function deleteSeries(id: string): Promise<void> {
  const resp = await fetch(`/api/admin/series/${id}`, {
    method: 'DELETE',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const raw = await resp.text();
    throw new Error(raw || 'Error al borrar serie');
  }
}

export async function reorderSeries(payload: { series_orders: { id: number; sort_order: number }[] }): Promise<ReorderSeriesResponse> {
  const resp = await fetch('/api/admin/series/reorder', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const raw = await resp.text();
    throw new Error(raw || 'Error al reordenar series');
  }

  return resp.json() as Promise<ReorderSeriesResponse>;
}