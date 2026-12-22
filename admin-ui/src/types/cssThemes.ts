/**
 * Tipos para la API admin de temas CSS (`/api/admin/css`).
 * Espejo del contrato del backend (idéntico a `/api/admin/templates`).
 */

export interface CssThemeSummary {
  name: string;
  version: number;
  is_active: boolean;
  is_embedded: boolean;
  description: string | null;
  updated_at: string | null;
}

export interface CssThemeDetail {
  name: string;
  version: number;
  css_content: string;
  is_active: boolean;
  is_embedded: boolean;
  description: string | null;
  updated_at: string | null;
  /**
   * CSS original embebido (solo lectura) que devuelve el backend en
   * GET /api/admin/css/{name} como `embedded_source` (p. ej. para `global`,
   * el contenido de `main.css`). Es `null` en los temas ad-hoc.
   */
  embedded_source?: string | null;
}

export interface CssThemeVersion {
  version: number;
  note?: string | null;
  created_at?: string | null;
  created_by?: string | null;
  /**
   * Contenido CSS de esa versión (campo `css_content` de
   * GET /api/admin/css/{name}/versions). `normalizeVersion` lo conserva
   * (espejo del contrato); la lista de historial solo muestra metadatos.
   */
  css_content?: string | null;
}

export interface CssThemeCreateRequest {
  name: string;
  css_content: string;
  note?: string;
}

export interface CssThemeUpdateRequest {
  css_content: string;
  note?: string;
}

export interface CssThemeUpdateResponse {
  name: string;
  version: number;
}

export interface CssThemeActivateResponse {
  ok: true;
  name: string;
}

export interface CssThemeDeleteResponse {
  ok: true;
}

export interface CssThemeListResponse {
  items: CssThemeSummary[];
  total: number;
  limit: number;
  offset: number;
}

export interface CssThemeVersionsResponse {
  items: CssThemeVersion[];
}