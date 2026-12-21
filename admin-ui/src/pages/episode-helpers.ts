import dayjs from 'dayjs';
import type { Dayjs } from 'dayjs';

/**
 * Slugs reservados por el backend (`is_reserved_slug` en `src/api/series.rs`).
 * Se replican aquí para validar en cliente antes de enviar el PUT.
 */
const RESERVED_EXACT: readonly string[] = [
  'contacto',
  'search',
  'admin',
  'sitemap',
  'feed',
  'health',
  'inbox',
  'mcp',
];

const RESERVED_PREFIXES: readonly string[] = ['sitemap', 'feed'];

export function isReservedSlug(slug: string): boolean {
  const lower = slug.trim().toLowerCase();
  if (RESERVED_EXACT.includes(lower)) return true;
  return RESERVED_PREFIXES.some((prefix) => lower.startsWith(prefix));
}

/**
 * Devuelve un mensaje de error si el slug no es válido, o `null` si lo es.
 * Un slug vacío es válido: el backend lo deriva del título.
 */
export function validateEpisodeSlug(slug: string): string | null {
  const trimmed = slug.trim();
  if (trimmed === '') return null;
  if (isReservedSlug(trimmed)) {
    return `El slug '${trimmed}' es reservado y no puede usarse`;
  }
  return null;
}

/** Convierte `published_at` del backend (RFC3339 o SQLite) a Dayjs. */
export function parsePublishedAt(value: string | null | undefined): Dayjs | null {
  if (!value) return null;
  const parsed = dayjs(value);
  return parsed.isValid() ? parsed : null;
}
