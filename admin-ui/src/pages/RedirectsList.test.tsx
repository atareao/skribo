import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryRouter, RouterProvider } from 'react-router-dom';
import { RedirectsList } from './RedirectsList';
import { renderWithProviders } from '../test/renderWithProviders';
import type { Redirect } from '../types/redirects';

function makeRedirect(overrides: Partial<Redirect> = {}): Redirect {
  return {
    id: '1',
    from_path: '/viejo/',
    to_path: '/nuevo/',
    status_code: 301,
    created_at: '2026-01-01 00:00:00',
    updated_at: '2026-01-01 00:00:00',
    series_id: null,
    pattern: null,
    hits: 0,
    ...overrides,
  };
}

function jsonResponse(body: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    json: async () => body,
    text: async () => JSON.stringify(body),
  } as Response;
}

type Call = { url: string; method: string };

function setupFetch(opts: { redirects?: Redirect[]; failList?: boolean } = {}) {
  const redirects = opts.redirects ?? [makeRedirect()];
  const calls: Call[] = [];
  const fetchMock = vi.fn(async (input: RequestInfo, init?: RequestInit) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method });

    if (method === 'GET' && url.startsWith('/api/admin/redirects')) {
      if (opts.failList) {
        return jsonResponse({ error: 'boom' }, 500);
      }
      return jsonResponse({ items: redirects, total: redirects.length, limit: 10, offset: 0 });
    }
    if (method === 'DELETE' && url.startsWith('/api/admin/redirects/')) {
      return jsonResponse({ ok: true });
    }
    return jsonResponse({ error: 'not found' }, 404);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}

function renderList() {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  const router = createMemoryRouter(
    [
      { path: '/admin/redirects', element: <RedirectsList /> },
      { path: '/admin/redirects/new', element: <div>Nueva redirección (ruta)</div> },
      { path: '/admin/redirects/:id', element: <div>Editor de redirección (ruta)</div> },
    ],
    { initialEntries: ['/admin/redirects'] },
  );
  const utils = renderWithProviders(
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return { ...utils, router };
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('RedirectsList: listado de redirecciones', () => {
  it('muestra el estado de carga y luego lista origen, patrón, destino, código y hits', async () => {
    const { calls } = setupFetch({
      redirects: [
        makeRedirect({ hits: 7 }),
        makeRedirect({
          id: '2',
          from_path: 'episodio/{number}',
          pattern: 'episodio/{number}',
          to_path: '/blog/{slug}/',
          status_code: 302,
          hits: 42,
        }),
      ],
    });
    renderList();

    expect(await screen.findByText('/viejo/')).toBeInTheDocument();
    expect(screen.getByText('episodio/{number}', { selector: 'code' })).toBeInTheDocument();
    expect(screen.getByText('/blog/{slug}/')).toBeInTheDocument();
    expect(screen.getByText('301')).toBeInTheDocument();
    expect(screen.getByText('302')).toBeInTheDocument();
    expect(screen.getByText('7')).toBeInTheDocument();
    expect(screen.getByText('42')).toBeInTheDocument();

    for (const header of ['Origen', 'Patrón', 'Destino', 'Código', 'Hits', 'Acciones']) {
      expect(screen.getByRole('columnheader', { name: header })).toBeInTheDocument();
    }
    expect(screen.getByRole('button', { name: 'Editar /viejo/' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Borrar /viejo/' })).toBeInTheDocument();

    const getCall = calls.find((c) => c.method === 'GET');
    expect(getCall?.url).toContain('/api/admin/redirects?');
    expect(getCall?.url).toContain('limit=10');
    expect(getCall?.url).toContain('offset=0');
  });

  it('muestra el estado vacío cuando no hay redirecciones', async () => {
    setupFetch({ redirects: [] });
    renderList();

    expect(await screen.findByText('No hay redirecciones que mostrar')).toBeInTheDocument();
  });

  it('muestra el error de carga', async () => {
    setupFetch({ failList: true });
    renderList();

    expect(await screen.findByText('Error al cargar redirecciones')).toBeInTheDocument();
  });

  it('el botón Nueva redirección navega al editor de creación', async () => {
    const user = userEvent.setup();
    setupFetch();
    renderList();

    await screen.findByText('/viejo/');
    await user.click(screen.getByRole('button', { name: 'Nueva redirección' }));

    expect(await screen.findByText('Nueva redirección (ruta)')).toBeInTheDocument();
  });

  it('el botón Editar navega al editor de la redirección', async () => {
    const user = userEvent.setup();
    setupFetch();
    renderList();

    await screen.findByText('/viejo/');
    await user.click(screen.getByRole('button', { name: 'Editar /viejo/' }));

    expect(await screen.findByText('Editor de redirección (ruta)')).toBeInTheDocument();
  });

  it('pide confirmación y elimina la redirección con DELETE', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderList();

    await screen.findByText('/viejo/');
    await user.click(screen.getByRole('button', { name: 'Borrar /viejo/' }));

    expect(await screen.findByText('¿Borrar esta redirección?')).toBeInTheDocument();

    const popover = await screen.findByRole('tooltip');
    await user.click(within(popover).getByRole('button', { name: 'Borrar' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'DELETE' && c.url === '/api/admin/redirects/1')).toBe(
        true,
      );
    });
    expect(await screen.findByText('Redirección eliminada')).toBeInTheDocument();
  });
});
