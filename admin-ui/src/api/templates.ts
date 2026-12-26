import { apiGet, apiSend } from './client';
import type {
  TemplateCreateRequest,
  TemplateDetail,
  TemplateListResponse,
  TemplatePreviewRequest,
  TemplatePreviewResponse,
  TemplatePutRequest,
  TemplateSummary,
  TemplateVersion,
} from '../types/templates';

/**
 * Cliente tipado de `/api/admin/templates`.
 *
 * Normaliza en la frontera dos variantes de cable ya observadas:
 * - Sobre: array plano o `{items}` (lista e historial).
 * - Nombres de campo: el contrato canónico (`modified`, `version`,
 *   `embedded_source`) y la variante del backend (`is_modified`,
 *   `current_version`, `original_source`). Así, un cambio de nombre en
 *   el backend no rompe la página ni obliga a tocarla.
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

function boolOrFalse(value: unknown): boolean {
  return value === true;
}

const DEFAULT_SELECTABLE = new Set([
  'post.html',
  'podcast.html',
  'show.html',
  'detail.html',
]);

/** Subconjunto seleccionable como plantilla de landing de serie. */
const DEFAULT_SELECTABLE_SERIES = new Set(['series.html']);

function normalizeSummary(value: unknown): TemplateSummary | null {
  if (!isRecord(value) || typeof value.name !== 'string') return null;
  const isDefault =
    typeof value.is_default === 'boolean'
      ? value.is_default
      : typeof value.is_custom === 'boolean'
        ? !value.is_custom
        : true;
  const isCustom = typeof value.is_custom === 'boolean' ? value.is_custom : !isDefault;
  const selectable = typeof value.selectable === 'boolean' ? value.selectable : DEFAULT_SELECTABLE.has(value.name);
  const selectable_series =
    typeof value.selectable_series === 'boolean'
      ? value.selectable_series
      : DEFAULT_SELECTABLE_SERIES.has(value.name);
  return {
    name: value.name,
    modified: boolOrFalse(value.modified ?? value.is_modified),
    version: numberOrNull(value.version ?? value.current_version),
    updated_at: stringOrNull(value.updated_at),
    is_default: isDefault,
    is_custom: isCustom,
    selectable,
    selectable_series,
  };
}

function normalizeDetail(value: unknown): TemplateDetail {
  if (!isRecord(value) || typeof value.name !== 'string') {
    throw new Error('Respuesta de plantilla no válida');
  }
  const isDefault =
    typeof value.is_default === 'boolean'
      ? value.is_default
      : typeof value.is_custom === 'boolean'
        ? !value.is_custom
        : true;
  const isCustom = typeof value.is_custom === 'boolean' ? value.is_custom : !isDefault;
  const selectable = typeof value.selectable === 'boolean' ? value.selectable : DEFAULT_SELECTABLE.has(value.name);
  const selectable_series =
    typeof value.selectable_series === 'boolean'
      ? value.selectable_series
      : DEFAULT_SELECTABLE_SERIES.has(value.name);
  return {
    name: value.name,
    source: stringOr(value.source, ''),
    embedded_source: stringOr(value.embedded_source ?? value.original_source, ''),
    version: numberOrNull(value.version ?? value.current_version),
    modified: boolOrFalse(value.modified ?? value.is_modified),
    updated_at: stringOrNull(value.updated_at),
    is_default: isDefault,
    is_custom: isCustom,
    selectable,
    selectable_series,
  };
}

function normalizeVersion(value: unknown): TemplateVersion | null {
  if (!isRecord(value)) return null;
  const version = numberOrNull(value.version);
  if (version === null) return null;
  return {
    version,
    note: stringOrNull(value.note),
    created_at: stringOrNull(value.created_at),
    created_by: stringOrNull(value.created_by),
    source: stringOrNull(value.source),
  };
}

function itemsFrom(value: unknown): unknown[] {
  if (Array.isArray(value)) return value;
  if (isRecord(value) && Array.isArray(value.items)) return value.items;
  return [];
}

export interface ListTemplatesParams {
  limit?: number;
  offset?: number;
}

export async function listTemplates(
  params: ListTemplatesParams = {},
  options: { signal?: AbortSignal } = {},
): Promise<TemplateListResponse> {
  const query = new URLSearchParams();
  if (params.limit !== undefined) query.set('limit', String(params.limit));
  if (params.offset !== undefined) query.set('offset', String(params.offset));
  const qs = query.toString();
  const raw = await apiGet<unknown>(
    `/api/admin/templates${qs ? `?${qs}` : ''}`,
    options.signal ? { signal: options.signal } : undefined,
  );
  const items = itemsFrom(raw).flatMap((item) => {
    const normalized = normalizeSummary(item);
    return normalized ? [normalized] : [];
  });
  // Compatibilidad: el backend puede responder array plano (legacy) o
  // sobre paginado {items,total,limit,offset}. Sin limit el backend
  // aplica su default (20); para listar todo hay que pedir un limit amplio.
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

export async function getTemplate(name: string): Promise<TemplateDetail> {
  const raw = await apiGet<unknown>(`/api/admin/templates/${encodeURIComponent(name)}`);
  return normalizeDetail(raw);
}

export function saveTemplate(name: string, payload: TemplatePutRequest): Promise<unknown> {
  return apiSend<unknown>(`/api/admin/templates/${encodeURIComponent(name)}`, {
    method: 'PUT',
    body: JSON.stringify(payload),
  });
}

export function previewTemplate(
  name: string,
  payload: TemplatePreviewRequest,
): Promise<TemplatePreviewResponse> {
  return apiSend<TemplatePreviewResponse>(`/api/admin/templates/${encodeURIComponent(name)}/preview`, {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export async function listTemplateVersions(name: string): Promise<TemplateVersion[]> {
  const raw = await apiGet<unknown>(`/api/admin/templates/${encodeURIComponent(name)}/versions`);
  return itemsFrom(raw).flatMap((item) => {
    const normalized = normalizeVersion(item);
    return normalized ? [normalized] : [];
  });
}

export function restoreTemplateVersion(name: string, version: number): Promise<unknown> {
  return apiSend<unknown>(
    `/api/admin/templates/${encodeURIComponent(name)}/versions/${version}/restore`,
    { method: 'POST' },
  );
}

export function resetTemplate(name: string): Promise<unknown> {
  return apiSend<unknown>(`/api/admin/templates/${encodeURIComponent(name)}/reset`, {
    method: 'POST',
  });
}

/**
 * Crea una plantilla. El POST real devuelve 201 con una `TemplateVersion`
 * (`{template_name, version, source, ...}`, sin `name`), no un
 * `TemplateDetail`: por eso el cuerpo se ignora y el llamador debe usar
 * el nombre ya enviado para cargar el detalle con `getTemplate(name)`.
 */
export async function createTemplate(payload: TemplateCreateRequest): Promise<void> {
  await apiSend<unknown>('/api/admin/templates', {
    method: 'POST',
    body: JSON.stringify(payload),
  });
}

export function deleteTemplate(name: string): Promise<unknown> {
  return apiSend<unknown>(`/api/admin/templates/${encodeURIComponent(name)}`, {
    method: 'DELETE',
  });
}
