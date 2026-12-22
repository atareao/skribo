/**
 * Tipos de redirecciones (espejo de la API admin `/api/admin/redirects`).
 */

export interface Redirect {
  id: string;
  from_path: string;
  to_path: string;
  status_code: number;
  created_at: string;
  updated_at: string;
  series_id?: number | null;
  pattern?: string | null;
  /** Contador de veces que la redirección fue servida públicamente (solo lectura). */
  hits: number;
}

export interface NewRedirect {
  from_path: string;
  to_path: string;
  status_code: number;
  series_id?: number | null;
  pattern?: string | null;
}

export interface ListRedirectsResponse {
  items: Redirect[];
  total: number;
  limit: number;
  offset: number;
}
