import { describe, it, expect, vi, beforeEach } from 'vitest';
import { ApiErrorClass } from './client';

describe('ApiErrorClass', () => {
  it('debe tener status y message', () => {
    const err = new ApiErrorClass('msg', 401);
    expect(err.status).toBe(401);
    expect(err.message).toBe('msg');
  });
});

describe('apiGet', () => {
  beforeEach(() => {
    vi.stubGlobal('fetch', () => Promise.resolve({
      ok: true,
      status: 200,
      json: () => Promise.resolve({ key: 'value' }),
    } as Response));
  });

  it('debe obtener datos exitosamente', async () => {
    const { apiGet } = await import('./client');
    const result = await apiGet<{ key: string }>('/test');
    expect(result).toEqual({ key: 'value' });
  });

  it('debe lanzar ApiErrorClass en 401', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: false,
        status: 401,
        statusText: 'Unauthorized',
        text: () => Promise.resolve(''),
        json: () => Promise.resolve({ error: 'unauthorized' }),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { apiGet } = await import('./client');
    try {
      await apiGet('/test');
      throw new Error('debería haber lanzado');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiErrorClass);
      expect((err as ApiErrorClass).status).toBe(401);
    }
  });

  it('debe lanzar ApiErrorClass en 403', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: false,
        status: 403,
        statusText: 'Forbidden',
        text: () => Promise.resolve(''),
        json: () => Promise.resolve({ error: 'forbidden' }),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { apiGet } = await import('./client');
    try {
      await apiGet('/test');
      throw new Error('debería haber lanzado');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiErrorClass);
      expect((err as ApiErrorClass).status).toBe(403);
    }
  });

  it('debe lanzar ApiErrorClass en 5xx', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: false,
        status: 500,
        statusText: 'Internal Server Error',
        text: () => Promise.resolve(''),
        json: () => Promise.resolve({ error: 'internal server error' }),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { apiGet } = await import('./client');
    try {
      await apiGet('/test');
      throw new Error('debería haber lanzado');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiErrorClass);
      expect((err as ApiErrorClass).status).toBe(500);
    }
  });

  it('debe lanzar ApiErrorClass cuando el cuerpo no es JSON', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: true,
        status: 200,
        // json lanza SyntaxError porque el cuerpo es HTML
        json: () => Promise.reject(new SyntaxError('Unexpected token <')),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { apiGet } = await import('./client');
    try {
      await apiGet('/test');
      throw new Error('debería haber lanzado');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiErrorClass);
      expect((err as ApiErrorClass).message).toContain('no es JSON');
    }
  });

  it('debe lanzar ApiErrorClass con mensaje del servidor', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: false,
        status: 400,
        statusText: 'Bad Request',
        text: () => Promise.resolve(''),
        json: () => Promise.resolve({ error: 'bad request' }),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { apiGet } = await import('./client');
    try {
      await apiGet('/test');
      throw new Error('debería haber lanzado');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiErrorClass);
      expect((err as ApiErrorClass).status).toBe(400);
    }
  });
});

describe('apiSend', () => {
  beforeEach(() => {
    vi.stubGlobal('fetch', () => Promise.resolve({
      ok: true,
      status: 200,
      json: () => Promise.resolve({ ok: true }),
    } as Response));
  });

  it('debe enviar datos exitosamente', async () => {
    const { apiSend } = await import('./client');
    const result = await apiSend<{ ok: boolean }>('/test', {
      method: 'POST',
      body: JSON.stringify({ key: 'value' }),
    });
    expect(result).toEqual({ ok: true });
  });

  it('debe lanzar ApiErrorClass en 401', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: false,
        status: 401,
        statusText: 'Unauthorized',
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { apiSend } = await import('./client');
    try {
      await apiSend('/test', { method: 'POST' });
      throw new Error('debería haber lanzado');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiErrorClass);
      expect((err as ApiErrorClass).status).toBe(401);
    }
  });

  it('debe lanzar ApiErrorClass en 403', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: false,
        status: 403,
        statusText: 'Forbidden',
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { apiSend } = await import('./client');
    try {
      await apiSend('/test', { method: 'POST' });
      throw new Error('debería haber lanzado');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiErrorClass);
      expect((err as ApiErrorClass).status).toBe(403);
    }
  });

  it('debe lanzar ApiErrorClass en 5xx', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: false,
        status: 500,
        statusText: 'Internal Server Error',
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { apiSend } = await import('./client');
    try {
      await apiSend('/test', { method: 'POST' });
      throw new Error('debería haber lanzado');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiErrorClass);
      expect((err as ApiErrorClass).status).toBe(500);
    }
  });

  it('debe lanzar ApiErrorClass cuando el cuerpo no es JSON', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.reject(new SyntaxError('Unexpected token <')),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { apiSend } = await import('./client');
    try {
      await apiSend('/test', { method: 'POST' });
      throw new Error('debería haber lanzado');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiErrorClass);
      expect((err as ApiErrorClass).message).toContain('no es JSON');
    }
  });

  it('debe lanzar ApiErrorClass con mensaje del servidor', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: false,
        status: 400,
        statusText: 'Bad Request',
        text: () => Promise.resolve(''),
        json: () => Promise.resolve({ error: 'bad request' }),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { apiSend } = await import('./client');
    try {
      await apiSend('/test', { method: 'POST' });
      throw new Error('debería haber lanzado');
    } catch (err) {
      expect(err).toBeInstanceOf(ApiErrorClass);
      expect((err as ApiErrorClass).status).toBe(400);
    }
  });
});