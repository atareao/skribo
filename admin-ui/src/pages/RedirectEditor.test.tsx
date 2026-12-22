import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryRouter, RouterProvider } from 'react-router-dom';
import RedirectEditor from './RedirectEditor';
import { renderWithProviders } from '../test/renderWithProviders';
import type { Redirect } from '../types/redirects';

function makeRedirect(overrides: Partial<Redirect> = {}): Redirect {
  return {
    id: '7',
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

type Call = { url: string; method: string; body: unknown };

function setupFetch(
  opts: {
    redirect?: Redirect;
    pageResponse?: () => Response;
  } = {},
) {
  const redirect = opts.redirect ?? makeRedirect();
  const calls: Call[] = [];
  const fetchMock = vi.fn(async (input: RequestInfo, init?: RequestInit) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    let body: unknown = null;
    if (typeof init?.body === 'string') {
      try {
        body = JSON.parse(init.body) as unknown;
      } catch {
        body = init.body;
      }
    }
    calls.push({ url, method, body });

    if (method === 'GET' && url.startsWith('/api/admin/redirects/')) {
      return opts.pageResponse ? opts.pageResponse() : jsonResponse(redirect);
    }
    if (method === 'PUT' && url.startsWith('/api/admin/redirects/')) {
      return jsonResponse({
        ...redirect,
        ...(body as Partial<Redirect>),
        updated_at: '2026-01-02 00:00:00',
      });
    }
    if (method === 'POST' && url === '/api/admin/redirects') {
      return jsonResponse({ ...makeRedirect(), ...(body as Partial<Redirect>), id: '99' }, 201);
    }
    if (method === 'DELETE' && url.startsWith('/api/admin/redirects/')) {
      return jsonResponse({ ok: true });
    }
    return jsonResponse({ error: 'not found' }, 404);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}

function renderEditor(path = '/admin/redirects/7') {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  const router = createMemoryRouter(
    [
      { path: '/admin/redirects', element: <div>Lista de redirecciones</div> },
      { path: '/admin/redirects/new', element: <RedirectEditor /> },
      { path: '/admin/redirects/:id', element: <RedirectEditor /> },
    ],
    { initialEntries: [path] },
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

describe('RedirectEditor: edición de redirecciones', () => {
  it('carga la redirección y precarga sus campos con el constructor de patrones', async () => {
    setupFetch({ redirect: makeRedirect({ pattern: 'episodio/{number}', to_path: '/blog/{slug}/' }) });
    renderEditor();

    expect(
      await screen.findByLabelText('Origen'),
    ).toHaveValue('/viejo/');
    expect(screen.getByLabelText('Destino')).toHaveValue('/blog/{slug}/');
    expect(screen.getByLabelText('Patrón de redirección')).toHaveValue('episodio/{number}');
    expect(screen.getByText('Tokens disponibles')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Eliminar' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Guardar cambios' })).toBeInTheDocument();
  });

  it('crea una redirección con POST desde /admin/redirects/new', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const { router } = renderEditor('/admin/redirects/new');

    await user.type(await screen.findByLabelText('Origen'), '/a');
    await user.type(screen.getByLabelText('Destino'), '/b');
    await user.click(screen.getByRole('button', { name: 'Crear redirección' }));

    await waitFor(() => {
      const post = calls.find((c) => c.method === 'POST');
      expect(post).toBeDefined();
      expect(post?.url).toBe('/api/admin/redirects');
      expect(post?.body).toEqual({
        from_path: '/a',
        to_path: '/b',
        status_code: 301,
        pattern: null,
      });
    });

    expect(await screen.findByText('Redirección creada')).toBeInTheDocument();
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/redirects/99');
    });
  });

  it('guarda cambios con PUT en una redirección existente', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderEditor();

    const toInput = await screen.findByLabelText('Destino');
    expect(toInput).toHaveValue('/nuevo/');
    await user.clear(toInput);
    await user.type(toInput, '/nuevo-destino/');
    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      const put = calls.find((c) => c.method === 'PUT');
      expect(put).toBeDefined();
      expect(put?.url).toBe('/api/admin/redirects/7');
      expect(put?.body).toEqual({
        from_path: '/viejo/',
        to_path: '/nuevo-destino/',
        status_code: 301,
        pattern: null,
      });
    });
    expect(await screen.findByText('Redirección guardada')).toBeInTheDocument();
  });

  it('inserta un token en el patrón con RedirectPatternBuilder y lo envía', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderEditor('/admin/redirects/new');

    await user.type(await screen.findByLabelText('Patrón de redirección'), 'episodio');
    await user.click(screen.getByLabelText('Insertar token {number}'));
    expect(screen.getByLabelText('Patrón de redirección')).toHaveValue('episodio{number}');
    await user.type(screen.getByLabelText('Origen'), 'episodio');
    await user.type(screen.getByLabelText('Destino'), '/blog/{{slug}/');
    await user.click(screen.getByRole('button', { name: 'Crear redirección' }));

    await waitFor(() => {
      const post = calls.find((c) => c.method === 'POST');
      expect(post?.body).toEqual({
        from_path: 'episodio',
        to_path: '/blog/{slug}/',
        status_code: 301,
        pattern: 'episodio{number}',
      });
    });
  });

  it('muestra 404 cuando la redirección no existe', async () => {
    setupFetch({ pageResponse: () => jsonResponse({ error: 'no encontrado' }, 404) });
    renderEditor('/admin/redirects/999');

    expect(await screen.findByText('Redirección no encontrada')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Volver a redirecciones' })).toBeInTheDocument();
  });

  it('valida campos vacíos y paths no same-site antes de enviar', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderEditor('/admin/redirects/new');

    await user.click(await screen.findByRole('button', { name: 'Crear redirección' }));
    expect(await screen.findByText('El origen es obligatorio y debe empezar por /')).toBeInTheDocument();
    expect(await screen.findByText('El destino es obligatorio y debe empezar por /')).toBeInTheDocument();

    await user.type(screen.getByLabelText('Origen'), '//externo.com');
    await user.type(screen.getByLabelText('Destino'), 'sin-barra');
    await user.click(screen.getByRole('button', { name: 'Crear redirección' }));

    expect(
      await screen.findByText('El origen debe ser un path same-site (p. ej. /ruta-antigua)'),
    ).toBeInTheDocument();
    expect(
      await screen.findByText('El destino debe ser un path same-site (p. ej. /ruta-antigua)'),
    ).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'POST')).toBe(false);
  });

  it('rechaza self-loop cuando no hay patrón', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderEditor('/admin/redirects/new');

    await user.type(await screen.findByLabelText('Origen'), '/MISMA/');
    await user.type(screen.getByLabelText('Destino'), '/misma');
    await user.click(screen.getByRole('button', { name: 'Crear redirección' }));

    expect(
      await screen.findByText('El destino no puede resolver al mismo path que el origen'),
    ).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'POST')).toBe(false);
  });

  it('elimina la redirección tras confirmar y vuelve al listado', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderEditor();

    await screen.findByLabelText('Origen');
    await user.click(screen.getByRole('button', { name: 'Eliminar' }));

    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getAllByText('Eliminar redirección').length).toBeGreaterThan(0);
    await user.click(within(dialog).getByRole('button', { name: 'Eliminar' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'DELETE' && c.url === '/api/admin/redirects/7')).toBe(
        true,
      );
    });
    expect(await screen.findByText('Lista de redirecciones')).toBeInTheDocument();
  });
});
