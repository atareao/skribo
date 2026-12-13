import { apiGet, apiSend } from './client';
import type {
  TemplateDetail,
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

function normalizeSummary(value: unknown): TemplateSummary | null {
  if (!isRecord(value) || typeof value.name !== 'string') return null;
  return {
    name: value.name,
    modified: boolOrFalse(value.modified ?? value.is_modified),
    version: numberOrNull(value.version ?? value.current_version),
    updated_at: stringOrNull(value.updated_at),
  };
}

function normalizeDetail(value: unknown): TemplateDetail {
  if (!isRecord(value) || typeof value.name !== 'string') {
    throw new Error('Respuesta de plantilla no válida');
  }
  return {
    name: value.name,
    source: stringOr(value.source, ''),
    embedded_source: stringOr(value.embedded_source ?? value.original_source, ''),
    version: numberOrNull(value.version ?? value.current_version),
    modified: boolOrFalse(value.modified ?? value.is_modified),
    updated_at: stringOrNull(value.updated_at),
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

export async function listTemplates(signal?: AbortSignal): Promise<TemplateSummary[]> {
  const raw = await apiGet<unknown>('/api/admin/templates', signal ? { signal } : undefined);
  return itemsFrom(raw).flatMap((item) => {
    const normalized = normalizeSummary(item);
    return normalized ? [normalized] : [];
  });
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
