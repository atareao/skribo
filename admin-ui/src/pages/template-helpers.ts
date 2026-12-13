/**
 * Helpers compartidos por las vistas de plantillas
 * (TemplatesList / TemplateNew / TemplateEdit).
 */

/**
 * Extrae el mensaje legible de un error de la API: el cliente lanza el
 * cuerpo crudo, que en este backend es JSON `{"error":"..."}` (también se
 * aceptan `detail`/`message`). Nunca se muestra JSON crudo al usuario.
 */
export function errorMessage(err: unknown, fallback: string): string {
  const raw = err instanceof Error ? err.message : fallback;
  if (!raw) return fallback;
  try {
    const parsed = JSON.parse(raw) as { error?: unknown; detail?: unknown; message?: unknown };
    for (const candidate of [parsed.error, parsed.detail, parsed.message]) {
      if (typeof candidate === 'string' && candidate) return candidate;
    }
    return fallback;
  } catch {
    return raw;
  }
}

export function formatVersion(value: number | null): string {
  return value === null ? '—' : String(value);
}

export function formatDate(value: string | null): string {
  return value ?? '—';
}

export const TEMPLATE_NAME_PATTERN = /^[a-z0-9]+(?:[-_][a-z0-9]+)*\.html$/;

export const STARTER_SOURCE =
  '{% extends "base.html" %}\n\n{% block content %}\n{% endblock %}\n';

export const TEMPLATE_NAME_ERROR =
  'Nombre no válido: usa minúsculas, dígitos, guiones o guiones bajos y termina en .html.';

export function isValidTemplateName(name: string): boolean {
  return TEMPLATE_NAME_PATTERN.test(name) && name.length <= 80;
}
