import { afterEach, describe, expect, it, vi } from 'vitest';
import { listComments } from './comments';
import type { ListCommentsResponse } from '../types/content';

function jsonResponse(body: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    json: async () => body,
    text: async () => JSON.stringify(body),
  } as Response;
}

function stubFetch() {
  const fetchMock = vi.fn(async (..._args: Parameters<typeof fetch>) =>
    jsonResponse({ items: [], total: 0, page: 1, per_page: 50 } satisfies ListCommentsResponse),
  );
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('listComments: parámetros de paginación', () => {
  it('construye la URL con page/per_page (contrato de ListCommentsParams en Rust)', async () => {
    const fetchMock = stubFetch();

    await listComments({ page: 3, per_page: 25, status: 'pending', episode_id: 7 });

    const url = String(fetchMock.mock.calls[0]?.[0]);
    expect(url).toBe('/api/admin/comments?page=3&per_page=25&status=pending&episode_id=7');
    expect(url).not.toContain('limit=');
    expect(url).not.toContain('offset=');
  });

  it('sin parámetros no añade query string', async () => {
    const fetchMock = stubFetch();

    await listComments();

    expect(String(fetchMock.mock.calls[0]?.[0])).toBe('/api/admin/comments');
  });
});
