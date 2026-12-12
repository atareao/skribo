export interface ApiError extends Error {
  status: number;
  message: string;
}

export class ApiErrorClass extends Error implements ApiError {
  constructor(message: string, public status: number) {
    super(message);
    this.name = 'ApiError';
    this.message = message;
    this.status = status;
  }
}

export async function apiGet<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, {
    credentials: 'include',
    headers: { Accept: 'application/json', ...(init?.headers || {}) },
    ...init,
  });

  if (response.status === 401 || response.status === 403) {
    throw new ApiErrorClass('Sesión expirada o no autorizada', response.status);
  }

  if (response.status >= 500) {
    throw new ApiErrorClass('Error interno del servidor', response.status);
  }

  if (!response.ok) {
    const text = await response.text();
    throw new ApiErrorClass(text || 'Error en la petición', response.status);
  }

  // Parseo JSON seguro: si el cuerpo no es JSON, lanzamos un error controlado
  let data: T;
  try {
    data = (await response.json()) as T;
  } catch {
    throw new ApiErrorClass('Respuesta del servidor no es JSON', response.status);
  }

  return data;
}

export async function apiSend<T>(path: string, init: RequestInit): Promise<T> {
  const response = await fetch(path, {
    credentials: 'include',
    headers: {
      'Content-Type': 'application/json',
      Accept: 'application/json',
      ...(init?.headers || {}),
    },
    ...init,
  });

  if (response.status === 401 || response.status === 403) {
    throw new ApiErrorClass('Sesión expirada o no autorizada', response.status);
  }

  if (response.status >= 500) {
    throw new ApiErrorClass('Error interno del servidor', response.status);
  }

  if (!response.ok) {
    const text = await response.text();
    throw new ApiErrorClass(text || 'Error en la petición', response.status);
  }

  let data: T;
  try {
    data = (await response.json()) as T;
  } catch {
    throw new ApiErrorClass('Respuesta del servidor no es JSON', response.status);
  }

  return data;
}