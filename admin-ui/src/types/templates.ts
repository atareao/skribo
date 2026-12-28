/**
 * Tipos para la API admin de plantillas (`/api/admin/templates`).
 * Son la forma canónica en el frontend; `src/api/templates.ts` mapea a
 * ella tanto el contrato (`modified`/`version`/`embedded_source`) como la
 * variante del backend (`is_modified`/`current_version`/`original_source`).
 */

export interface TemplateSummary {
  name: string;
  modified: boolean;
  version: number | null;
  updated_at: string | null;
  /** true si es una plantilla embebida (default del sistema). */
  is_default: boolean;
  /** true si es una plantilla ad-hoc (no embebida). */
  is_custom: boolean;
  /** true si se puede seleccionar como template_name de un post. */
  selectable: boolean;
  /** true si se puede seleccionar como plantilla de landing de serie. */
  selectable_series: boolean;
}

export interface TemplateDetail {
  name: string;
  source: string;
  embedded_source: string;
  version: number | null;
  modified: boolean;
  updated_at: string | null;
  /** true si es una plantilla embebida (default del sistema). */
  is_default: boolean;
  /** true si es una plantilla ad-hoc (no embebida). */
  is_custom: boolean;
  /** true si se puede seleccionar como template_name de un post. */
  selectable: boolean;
  /** true si se puede seleccionar como plantilla de landing de serie. */
  selectable_series: boolean;
}

export interface TemplateVersion {
  version: number;
  note?: string | null;
  created_at?: string | null;
  created_by?: string | null;
  source?: string | null;
}

export interface TemplatePreviewRequest {
  source: string;
  slug?: string;
}

export interface TemplatePreviewResponse {
  html: string;
}

export interface TemplatePutRequest {
  source: string;
  note?: string;
}

export interface TemplateCreateRequest {
  name: string;
  source: string;
  note?: string;
}

export interface TemplateListResponse {
  items: TemplateSummary[];
  total: number;
  limit: number;
  offset: number;
}
