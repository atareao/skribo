/**
 * Lógica pura del formulario de configuración (`SettingsForm`):
 * - valores iniciales del formulario
 * - construcción del payload de guardado (PUT) respetando secretos enmascarados
 * - construcción del payload de prueba por integración (POST /settings/test/{cat})
 *
 * Contrato backend (ver `src/api.rs` y `src/config/settings.rs`):
 * - Los secretos (`is_secret: true`) NUNCA llegan en claro: la respuesta trae
 *   `{"has_value": bool, "masked": "••••••••••••"}` (sin `value`).
 * - En `PUT /api/admin/settings` solo se actualizan las claves presentes en el
 *   cuerpo: si una clave no se envía, el backend conserva el valor previo.
 *   Por tanto, un secreto NO tocado se omite del payload (nunca se envía la
 *   máscara como valor real).
 * - En `POST /api/admin/settings/test/{cat}` el backend exige el campo del
 *   secreto y resuelve `MASKED_SECRET` al secreto persistido (`resolve_secret`);
 *   si se envía vacío, la prueba falla por credenciales incompletas.
 */
import { MASKED_SECRET, type SettingValue } from '../types/content';

export type SettingValues = Record<string, string>;

/** Aplana las categorías de la respuesta en una lista de settings. */
export function flattenSettings(
  categories: Record<string, SettingValue[]> | undefined,
): SettingValue[] {
  if (!categories) return [];
  return Object.values(categories).flat();
}

/** Valores iniciales del formulario: los secretos arrancan siempre vacíos. */
export function initialSettingsValues(settings: readonly SettingValue[]): SettingValues {
  const values: SettingValues = {};
  for (const s of settings) {
    values[s.key] = s.is_secret ? '' : (s.value ?? '');
  }
  return values;
}

/**
 * Payload de `PUT /api/admin/settings`.
 * - No secretos: se envían siempre con su valor actual.
 * - Secretos tocados: se envía el valor introducido (cadena vacía = borrar).
 * - Secretos NO tocados: se omiten (el backend conserva el valor previo y
 *   nunca se manda la máscara como valor real).
 */
export function buildSettingsPayload(
  settings: readonly SettingValue[],
  values: SettingValues,
  touchedSecrets: ReadonlySet<string>,
): SettingValues {
  const payload: SettingValues = {};
  for (const s of settings) {
    if (s.is_secret) {
      if (!touchedSecrets.has(s.key)) continue;
      payload[s.key] = values[s.key] ?? '';
      continue;
    }
    payload[s.key] = values[s.key] ?? s.value ?? '';
  }
  return payload;
}

/**
 * Campos (sin prefijo de categoría) que espera cada endpoint
 * `POST /api/admin/settings/test/{categoría}` según los payloads del backend.
 */
export const INTEGRATION_TEST_FIELDS: Record<string, readonly string[]> = {
  matrix: ['homeserver', 'room_id', 'access_token'],
  valet: ['endpoint', 'api_key'],
  mastodon: ['instance_url', 'client_id', 'client_secret', 'access_token'],
  opengist: ['instance_url', 'api_token'],
  umami: ['script_url', 'website_id'],
  mail: ['api_url', 'api_key'],
};

/** Heurística por nombre de campo para secretos no presentes en el catálogo. */
const SECRET_FIELD_NAMES: ReadonlySet<string> = new Set([
  'access_token',
  'api_key',
  'api_token',
  'client_secret',
]);

export function isIntegrationCategory(category: string): boolean {
  return Object.prototype.hasOwnProperty.call(INTEGRATION_TEST_FIELDS, category);
}

/**
 * Payload de `POST /api/admin/settings/test/{category}` con los valores
 * actuales del formulario (sin guardar). Los campos secretos no tocados se
 * envían como `MASKED_SECRET` si hay valor persistido (el backend lo resuelve
 * al secreto real) o vacíos si no lo hay.
 */
export function buildTestPayload(
  category: string,
  settingsByKey: ReadonlyMap<string, SettingValue>,
  values: SettingValues,
  touchedSecrets: ReadonlySet<string>,
): SettingValues {
  const fields = INTEGRATION_TEST_FIELDS[category];
  if (!fields) return {};
  const payload: SettingValues = {};
  for (const field of fields) {
    const key = `${category}.${field}`;
    const setting = settingsByKey.get(key);
    const isSecret = setting ? setting.is_secret : SECRET_FIELD_NAMES.has(field);
    if (isSecret) {
      if (touchedSecrets.has(key)) {
        payload[field] = values[key] ?? '';
      } else {
        payload[field] = setting?.has_value ? (setting.masked ?? MASKED_SECRET) : '';
      }
      continue;
    }
    payload[field] = values[key] ?? setting?.value ?? '';
  }
  return payload;
}
