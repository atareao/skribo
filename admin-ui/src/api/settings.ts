import type { SettingsResponse, SettingsTestResult } from '../types/content';

export async function getSettings(): Promise<SettingsResponse> {
  const resp = await fetch('/api/admin/settings', {
    method: 'GET',
    headers: { 'Accept': 'application/json', 'Content-Type': 'application/json' },
    credentials: 'include',
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || 'Error al obtener configuración');
  }

  return resp.json() as Promise<SettingsResponse>;
}

export async function testSettings(category: string, values: Record<string, string>): Promise<SettingsTestResult> {
  const resp = await fetch(`/api/admin/settings/test/${category}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(values),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || 'Error al probar configuración');
  }

  return resp.json() as Promise<SettingsTestResult>;
}

export async function updateSettings(payload: Record<string, string>): Promise<void> {
  const resp = await fetch('/api/admin/settings', {
    method: 'PUT',
    headers: { 'Content-Type': 'application/json' },
    credentials: 'include',
    body: JSON.stringify(payload),
  });

  if (resp.status === 401 || resp.status === 403) {
    throw new Error('Sesión expirada o no autorizada');
  }
  if (!resp.ok) {
    const text = await resp.text();
    throw new Error(text || 'Error al actualizar configuración');
  }
}