import { apiGet, apiSend } from './client';
import type { SettingsResponse, SettingsTestResult } from '../types/content';

/**
 * El backend responde los errores 4xx como `{"error":"..."}` en el cuerpo
 * (texto JSON dentro de `ApiErrorClass.message`). Extraemos el mensaje
 * legible para mostrarlo tal cual en la UI; si el cuerpo no es JSON,
 * devolvemos el texto recibido o un mensaje de reserva.
 */
function friendlyError(err: unknown, fallback: string): Error {
  if (err instanceof Error) {
    const raw = err.message;
    try {
      const parsed = JSON.parse(raw) as { error?: unknown };
      if (typeof parsed.error === 'string' && parsed.error.trim() !== '') {
        return new Error(parsed.error);
      }
    } catch {
      // Cuerpo no JSON: usamos el texto tal cual.
    }
    if (raw.trim() !== '') return new Error(raw);
  }
  return new Error(fallback);
}

/** GET /api/admin/settings — settings agrupados por categoría. */
export async function getSettings(): Promise<SettingsResponse> {
  try {
    return await apiGet<SettingsResponse>('/api/admin/settings');
  } catch (err) {
    throw friendlyError(err, 'No se pudo cargar la configuración');
  }
}

/**
 * POST /api/admin/settings/test/{category} — prueba de integración.
 * El cuerpo son los campos de la categoría (sin prefijo); el backend
 * resuelve la máscara (`MASKED_SECRET`) al secreto persistido.
 */
export async function testSettings(
  category: string,
  values: Record<string, string>,
): Promise<SettingsTestResult> {
  try {
    return await apiSend<SettingsTestResult>(
      `/api/admin/settings/test/${encodeURIComponent(category)}`,
      { method: 'POST', body: JSON.stringify(values) },
    );
  } catch (err) {
    throw friendlyError(err, 'No se pudo ejecutar la prueba de conexión');
  }
}

/**
 * PUT /api/admin/settings — actualiza los settings recibidos.
 * Solo se actualizan las claves presentes en `payload`: los secretos
 * enmascarados que el usuario no ha tocado NO se envían.
 */
export async function updateSettings(payload: Record<string, string>): Promise<void> {
  try {
    await apiSend<{ ok: boolean; error?: string }>('/api/admin/settings', {
      method: 'PUT',
      body: JSON.stringify(payload),
    });
  } catch (err) {
    throw friendlyError(err, 'No se pudieron guardar los ajustes');
  }
}
