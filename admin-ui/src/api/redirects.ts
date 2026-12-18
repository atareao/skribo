import type { Redirect, ListRedirectsResponse } from '../types/redirects';

export async function listRedirects(params: { limit?: number; offset?: number } = {}): Promise<ListRedirectsResponse> {
  const search = new URLSearchParams();
  if (params.limit !== undefined) search.set('limit', String(params.limit));
  if (params.offset !== undefined) search.set('offset', String(params.offset));
  const qs = search.toString();
  const url = `/api/admin/redirects${qs ? `?${qs}` : ''}`;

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
    throw new Error(raw || 'Error al listar redirecciones');
  }

  return resp.json() as Promise<ListRedirectsResponse>;
}

export async function createRedirect(payload: { from_path: string; to_path: string; status_code: number }): Promise<Redirect> {
  const resp = await fetch('/api/admin/redirects', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    throw new Error('Error al crear redirección');
  }

  return resp.json() as Promise<Redirect>;
}

export async function getRedirect(id: string): Promise<Redirect> {
  const resp = await fetch(`/api/admin/redirects/${id}`, {
    method: 'GET',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const raw = await resp.text();
    throw new Error(raw || 'Error al obtener redirección');
  }

  return resp.json() as Promise<Redirect>;
}

export async function updateRedirect(id: string, payload: { from_path: string; to_path: string; status_code: number }): Promise<Redirect> {
  const resp = await fetch(`/api/admin/redirects/${id}`, {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    throw new Error('Error al actualizar redirección');
  }

  return resp.json() as Promise<Redirect>;
}

export async function deleteRedirect(id: string): Promise<void> {
  const resp = await fetch(`/api/admin/redirects/${id}`, {
    method: 'DELETE',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    throw new Error('Error al borrar redirección');
  }
}