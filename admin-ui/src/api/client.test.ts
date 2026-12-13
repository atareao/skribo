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

describe('uploadMedia', () => {
  it('usa FormData y no fija Content-Type manualmente', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: true,
        status: 201,
        json: () => Promise.resolve({ id: 'm1' }),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { uploadMedia } = await import('./client');
    const file = new File(['contenido'], 'foto.png', { type: 'image/png' });
    await uploadMedia(file);

    expect(fetchMock).toHaveBeenCalledTimes(1);
    const init = (fetchMock.mock.calls[0] as unknown as [unknown, RequestInit] | undefined)?.[1];
    expect(init?.method).toBe('POST');
    expect(init?.body).toBeInstanceOf(FormData);
    const form = init?.body as FormData;
    expect(form.get('file')).toBeInstanceOf(File);
    const headers = (init?.headers ?? {}) as Record<string, string>;
    expect(Object.keys(headers).some((k) => k.toLowerCase() === 'content-type')).toBe(false);
  });

  it('lanza ApiErrorClass 413 con el mensaje del servidor', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: false,
        status: 413,
        statusText: 'Payload Too Large',
        text: () => Promise.resolve(JSON.stringify({ error: 'Fichero demasiado grande' })),
        json: () => Promise.resolve({ error: 'Fichero demasiado grande' }),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { uploadMedia } = await import('./client');
    const file = new File(['x'], 'grande.png', { type: 'image/png' });
    await expect(uploadMedia(file)).rejects.toMatchObject({ status: 413 });
  });
});

describe('deleteMedia', () => {
  it('maneja 204 sin lanzar y usa DELETE', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: true,
        status: 204,
        json: () => Promise.resolve({}),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { deleteMedia } = await import('./client');
    await expect(deleteMedia('id-1')).resolves.toBeUndefined();

    expect(fetchMock).toHaveBeenCalledTimes(1);
    const call = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
    expect(call[0]).toContain('/api/admin/media/id-1');
    expect(call[1].method).toBe('DELETE');
  });
});

describe('deletePost', () => {
  it('maneja 204 sin lanzar y usa DELETE con encodeURIComponent', async () => {
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: true,
        status: 204,
        json: () => Promise.resolve({}),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { deletePost } = await import('./client');
    // ID con caracteres que deben codificarse en la URL.
    await expect(deletePost('id 1/2?x=1')).resolves.toBeUndefined();

    expect(fetchMock).toHaveBeenCalledTimes(1);
    const call = fetchMock.mock.calls[0] as unknown as [string, RequestInit];
    expect(call[0]).toContain(`/api/admin/posts/${encodeURIComponent('id 1/2?x=1')}`);
    expect(call[1].method).toBe('DELETE');
  });
});
