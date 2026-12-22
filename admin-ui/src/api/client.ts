import type { MediaFile, MediaListResponse } from '../types/content';

export interface ApiError extends Error {
  status: number;
  message: string;
}

export class ApiErrorClass extends Error implements ApiError {
  constructor(message: string, public status: number) {
    super(message);
    this.name = 'ApiError';
    this.message = message;
    this.status = status;
  }
}

// Registro a nivel de módulo para propagar 401/403 a la sesión
let unauthorizedHandler: (() => void) | null = null;
export function setUnauthorizedHandler(handler: (() => void) | null): void {
  unauthorizedHandler = handler;
}

// Función que gestiona el ciclo completo de una petición API:
// fetch, validación de status 401/403 (llama al handler), 5xx, errores y parseo JSON.
async function apiRequest<T>(
  input: RequestInfo,
  init: RequestInit
): Promise<T> {
  const response = await fetch(input, {
    credentials: 'include',
    headers: { Accept: 'application/json', ...(init?.headers || {}) },
    ...init,
  });

  // --- NUEVO: propagar 401/403 al contexto de sesión antes de lanzar ---
  if (response.status === 401 || response.status === 403) {
    unauthorizedHandler?.();
    throw new ApiErrorClass('Sesión expirada o no autorizada', response.status);
  }
  // --------------------------------------------------------------

  if (response.status >= 500) {
    throw new ApiErrorClass('Error interno del servidor', response.status);
  }

  if (!response.ok) {
    const text = await response.text();
    throw new ApiErrorClass(text || 'Error en la petición', response.status);
  }

  if (response.status === 204) {
    return undefined as T;
  }

  // Parseo JSON seguro: si el cuerpo no es JSON, lanzamos un error controlado
  let data: T;
  try {
    data = (await response.json()) as T;
  } catch {
    throw new ApiErrorClass('Respuesta del servidor no es JSON', response.status);
  }

  return data;
}

export async function apiGet<T>(path: string, init?: RequestInit): Promise<T> {
  return apiRequest<T>(path, init ?? {});
}

export async function apiSend<T>(path: string, init: RequestInit): Promise<T> {
  // apiSend lee Content-Type de init.headers; apiRequest usa Accept genérico.
  // Ajustamos headers para apiSend: añadimos Content-Type obligatorio.
  const enhancedInit: RequestInit = {
    ...init,
    headers: {
      'Content-Type': 'application/json',
      Accept: 'application/json',
      ...(init?.headers || {}),
    },
  };
  return apiRequest<T>(path, enhancedInit);
}

export async function listMedia(
  params: { limit?: number; offset?: number } = {},
): Promise<MediaListResponse> {
  const search = new URLSearchParams();
  if (params.limit !== undefined) search.set('limit', String(params.limit));
  if (params.offset !== undefined) search.set('offset', String(params.offset));
  const qs = search.toString();
  return apiGet<MediaListResponse>(`/api/admin/media${qs ? `?${qs}` : ''}`);
}

export async function uploadMedia(
  file: File,
  meta: { alt_text?: string; caption?: string } = {},
): Promise<MediaFile> {
  const form = new FormData();
  form.append('file', file);
  if (meta.alt_text !== undefined) form.append('alt_text', meta.alt_text);
  if (meta.caption !== undefined) form.append('caption', meta.caption);
  // No fijar Content-Type: el navegador añade el boundary multipart.
  return apiRequest<MediaFile>('/api/admin/media', { method: 'POST', body: form });
}

export async function updateMedia(
  id: string,
  payload: { alt_text?: string | null; caption?: string | null },
): Promise<MediaFile> {
  return apiSend<MediaFile>(`/api/admin/media/${encodeURIComponent(id)}`, {
    method: 'PATCH',
    body: JSON.stringify(payload),
  });
}

export async function deleteMedia(id: string): Promise<void> {
  await apiRequest<void>(`/api/admin/media/${encodeURIComponent(id)}`, { method: 'DELETE' });
}

export async function deletePost(id: string): Promise<void> {
  await apiRequest<void>(`/api/admin/posts/${encodeURIComponent(id)}`, { method: 'DELETE' });
}
