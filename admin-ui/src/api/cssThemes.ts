import { apiGet, apiSend } from './client';
import type {
  CssThemeActivateResponse,
  CssThemeCreateRequest,
  CssThemeDeleteResponse,
  CssThemeDetail,
  CssThemeListResponse,
  CssThemeSummary,
  CssThemeUpdateRequest,
  CssThemeUpdateResponse,
  CssThemeVersion,
} from '../types/cssThemes';

/**
 * Cliente tipado de `/api/admin/css`.
 *
 * El listado (`GET /api/admin/css?limit&offset`) devuelve paginado.
 * El detalle (`GET /api/admin/css/{name}`) incluye `css_content`.
 * Historial, restore, reset, activate siguen el patrón de templates.
 */

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null;
}

function stringOr(value: unknown, fallback: string): string {
  return typeof value === 'string' ? value : fallback;
}

function stringOrNull(value: unknown): string | null {
  return typeof value === 'string' && value ? value : null;
}

function numberOrNull(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

function boolOr(value: unknown, fallback: boolean): boolean {
  return typeof value === 'boolean' ? value : fallback;
}

function itemsFrom(value: unknown): unknown[] {
  if (Array.isArray(value)) return value;
  if (isRecord(value) && Array.isArray(value.items)) return value.items;
  return [];
}

function normalizeSummary(value: unknown): CssThemeSummary | null {
  if (!isRecord(value) || typeof value.name !== 'string') return null;
  return {
    name: value.name,
    version: numberOrNull(value.version) ?? 0,
    is_active: boolOr(value.is_active, false),
    is_embedded: boolOr(value.is_embedded, false),
    description: stringOrNull(value.description),
    updated_at: stringOrNull(value.updated_at),
  };
}

function normalizeDetail(value: unknown): CssThemeDetail {
  if (!isRecord(value) || typeof value.name !== 'string') {
    throw new Error('Respuesta de tema CSS no válida');
  }
  return {
    name: value.name,
    version: numberOrNull(value.version) ?? 0,
    css_content: stringOr(value.css_content, ''),
    is_active: boolOr(value.is_active, false),
    is_embedded: boolOr(value.is_embedded, false),
    description: stringOrNull(value.description),
    updated_at: stringOrNull(value.updated_at),
    // `embedded_source`: original embebido que devuelve el backend en
    // GET /api/admin/css/{name} (para `global`, el contenido de `main.css`).
    embedded_source: stringOrNull(value.embedded_source),
  };
}

function normalizeVersion(value: unknown): CssThemeVersion | null {
  if (!isRecord(value)) return null;
  const version = numberOrNull(value.version);
  if (version === null) return null;
  return {
    version,
    note: stringOrNull(value.note),
    created_at: stringOrNull(value.created_at),
    created_by: stringOrNull(value.created_by),
    // El backend lo devuelve como `css_content`; se conserva por fidelidad.
    css_content: stringOrNull(value.css_content),
  };
}

export interface ListCssThemesParams {
  limit?: number;
  offset?: number;
}

export async function listCssThemes(
  params: ListCssThemesParams = {},
  options: { signal?: AbortSignal } = {},
): Promise<CssThemeListResponse> {
  const query = new URLSearchParams();
  if (params.limit !== undefined) query.set('limit', String(params.limit));
  if (params.offset !== undefined) query.set('offset', String(params.offset));
  const qs = query.toString();
  const raw = await apiGet<unknown>(
    `/api/admin/css${qs ? `?${qs}` : ''}`,
    options.signal ? { signal: options.signal } : undefined,
  );
  const items = itemsFrom(raw).flatMap((item) => {
    const normalized = normalizeSummary(item);
    return normalized ? [normalized] : [];
  });
  if (isRecord(raw) && typeof raw.total === 'number') {
    const total = raw.total;
    const limit = typeof raw.limit === 'number' ? raw.limit : params.limit ?? items.length;
    const offset = typeof raw.offset === 'number' ? raw.offset : params.offset ?? 0;
    return { items, total, limit, offset };
  }
  const total = items.length;
  const limit = params.limit ?? total;
  const offset = params.offset ?? 0;
  return { items, total, limit, offset };
}

export async function getCssTheme(name: string): Promise<CssThemeDetail> {
  const raw = await apiGet<unknown>(`/api/admin/css/${encodeURIComponent(name)}`);
  return normalizeDetail(raw);
}

export function createCssTheme(payload: CssThemeCreateRequest): Promise<void> {
  return apiSend<void>('/api/admin/css', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function saveCssTheme(name: string, payload: CssThemeUpdateRequest): Promise<CssThemeUpdateResponse> {
  return apiSend<CssThemeUpdateResponse>(`/api/admin/css/${encodeURIComponent(name)}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  });
}

export async function listCssThemeVersions(name: string): Promise<CssThemeVersion[]> {
  const raw = await apiGet<unknown>(`/api/admin/css/${encodeURIComponent(name)}/versions`);
  return itemsFrom(raw).flatMap((item) => {
    const normalized = normalizeVersion(item);
    return normalized ? [normalized] : [];
  });
}

export function restoreCssThemeVersion(name: string, version: number): Promise<CssThemeUpdateResponse> {
  return apiSend<CssThemeUpdateResponse>(
    `/api/admin/css/${encodeURIComponent(name)}/versions/${version}/restore`,
    { method: 'POST' },
  );
}

export function resetCssTheme(name: string): Promise<CssThemeUpdateResponse> {
  return apiSend<CssThemeUpdateResponse>(`/api/admin/css/${encodeURIComponent(name)}/reset`, {
    method: 'POST',
  });
}

export function activateCssTheme(name: string): Promise<CssThemeActivateResponse> {
  return apiSend<CssThemeActivateResponse>(
    `/api/admin/css/${encodeURIComponent(name)}/activate`,
    { method: 'POST' },
  );
}

export function deleteCssTheme(name: string): Promise<CssThemeDeleteResponse> {
  return apiSend<CssThemeDeleteResponse>(`/api/admin/css/${encodeURIComponent(name)}`, {
    method: 'DELETE',
  });
}