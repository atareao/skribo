import type { Page, ListPagesResponse } from '../types/content';

export async function listPages(params: { limit?: number; offset?: number; status?: string; q?: string } = {}): Promise<ListPagesResponse> {
  const search = new URLSearchParams();
  if (params.limit !== undefined) search.set('limit', String(params.limit));
  if (params.offset !== undefined) search.set('offset', String(params.offset));
  if (params.status !== undefined) search.set('status', params.status);
  if (params.q !== undefined && params.q !== '') search.set('q', params.q);
  const qs = search.toString();
  const url = `/api/admin/pages${qs ? `?${qs}` : ''}`;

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
    throw new Error(raw || 'Error al listar páginas');
  }

  return resp.json() as Promise<ListPagesResponse>;
}

export async function createPage(payload: { slug: string; title: string; content_md: string; content_html?: string | null; seo_title?: string | null; seo_description?: string | null; seo_json_ld?: string | null; status: string; template: string }): Promise<Page> {
  const resp = await fetch('/api/admin/pages', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    throw new Error('Error al crear página');
  }

  return resp.json() as Promise<Page>;
}

export async function getPage(id: string): Promise<Page> {
  const resp = await fetch(`/api/admin/pages/${id}`, {
    method: 'GET',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const raw = await resp.text();
    throw new Error(raw || 'Error al obtener página');
  }

  return resp.json() as Promise<Page>;
}

export async function updatePage(id: string, payload: { slug: string; title: string; content_md: string; content_html?: string | null; seo_title?: string | null; seo_description?: string | null; seo_json_ld?: string | null; status: string; template: string }): Promise<Page> {
  const resp = await fetch(`/api/admin/pages/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    throw new Error('Error al actualizar página');
  }

  return resp.json() as Promise<Page>;
}

export async function deletePage(id: string): Promise<void> {
  const resp = await fetch(`/api/admin/pages/${id}`, {
    method: 'DELETE',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    throw new Error('Error al borrar página');
  }
}