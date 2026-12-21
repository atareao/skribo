import type { Comment, ListCommentsResponse } from '../types/content';

export interface ListCommentsParams {
  page?: number;
  per_page?: number;
  status?: string;
  episode_id?: number;
}

export async function listComments(params: ListCommentsParams = {}): Promise<ListCommentsResponse> {
  const search = new URLSearchParams();
  if (params.page !== undefined) search.set('page', String(params.page));
  if (params.per_page !== undefined) search.set('per_page', String(params.per_page));
  if (params.status !== undefined) search.set('status', params.status);
  if (params.episode_id !== undefined) search.set('episode_id', String(params.episode_id));
  const qs = search.toString();
  const url = `/api/admin/comments${qs ? `?${qs}` : ''}`;

  const resp = await fetch(url, {
    method: 'GET',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    throw new Error('Error al listar comentarios');
  }

  return resp.json() as Promise<ListCommentsResponse>;
}

export async function approveComment(id: number): Promise<Comment> {
  const resp = await fetch(`/api/admin/comments/${id}/approve`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    throw new Error('Error al aprobar comentario');
  }

  return resp.json() as Promise<Comment>;
}

export async function spamComment(id: number): Promise<Comment> {
  const resp = await fetch(`/api/admin/comments/${id}/spam`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    throw new Error('Error marcar como spam');
  }

  return resp.json() as Promise<Comment>;
}

export async function replyComment(id: number, payload: { content_md: string; author_name?: string | null }): Promise<Comment> {
  const resp = await fetch(`/api/admin/comments/${id}/reply`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    throw new Error('Error al responder comentario');
  }

  return resp.json() as Promise<Comment>;
}

export async function deleteComment(id: number): Promise<void> {
  const resp = await fetch(`/api/admin/comments/${id}`, {
    method: 'DELETE',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    throw new Error('Error al borrar comentario');
  }
}