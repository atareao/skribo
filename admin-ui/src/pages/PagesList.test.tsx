import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import { setupUser } from '../test-utils/user';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryRouter, RouterProvider } from 'react-router-dom';
import { PagesList } from './PagesList';
import { renderWithProviders } from '../test/renderWithProviders';
import type { Page } from '../types/content';

function makePage(overrides: Partial<Page> = {}): Page {
  return {
    id: '7',
    slug: 'sobre-nosotros',
    title: 'Sobre nosotros',
    content_md: '# Sobre nosotros',
    content_html: '<h1>Sobre nosotros</h1>',
    seo_title: null,
    seo_description: null,
    seo_json_ld: null,
    status: 'published',
    template: 'page.html.j2',
    created_at: '2026-01-01 00:00:00',
    updated_at: '2026-01-01 00:00:00',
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

function setupFetch(opts: { pages?: Page[]; failList?: boolean } = {}) {
  const pages = opts.pages ?? [makePage()];
  const calls: Call[] = [];
  const fetchMock = vi.fn(async (input: RequestInfo, init?: RequestInit) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method });

    if (method === 'GET' && url.startsWith('/api/admin/pages')) {
      if (opts.failList) {
        return jsonResponse({ error: 'boom' }, 500);
      }
      return jsonResponse({ items: pages, total: pages.length, limit: 10, offset: 0 });
    }
    if (method === 'DELETE' && url.startsWith('/api/admin/pages/')) {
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
      { path: '/admin/pages', element: <PagesList /> },
      { path: '/admin/pages/new', element: <div>Nueva página (ruta)</div> },
      { path: '/admin/pages/:id', element: <div>Editor de página (ruta)</div> },
    ],
    { initialEntries: ['/admin/pages'] },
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

describe('PagesList: listado de páginas', () => {
  it('muestra el estado de carga y luego lista las páginas con estado', async () => {
    setupFetch();
    renderList();

    expect(await screen.findByText('Sobre nosotros')).toBeInTheDocument();
    expect(screen.getByText('sobre-nosotros')).toBeInTheDocument();
    expect(screen.getByText('Publicado')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Editar Sobre nosotros' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Borrar Sobre nosotros' })).toBeInTheDocument();
  });

  it('muestra el estado vacío cuando no hay páginas', async () => {
    setupFetch({ pages: [] });
    renderList();

    expect(await screen.findByText('No hay páginas que mostrar')).toBeInTheDocument();
  });

  it('muestra el error de carga', async () => {
    setupFetch({ failList: true });
    renderList();

    expect(await screen.findByText('Error al cargar páginas')).toBeInTheDocument();
  });

  it('el botón Nueva página navega al editor de creación', async () => {
    const user = setupUser();
    setupFetch();
    renderList();

    await screen.findByText('Sobre nosotros');
    await user.click(screen.getByRole('button', { name: 'Nueva página' }));

    expect(await screen.findByText('Nueva página (ruta)')).toBeInTheDocument();
  });

  it('pide confirmación y elimina la página con DELETE', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    renderList();

    await screen.findByText('Sobre nosotros');
    await user.click(screen.getByRole('button', { name: 'Borrar Sobre nosotros' }));

    expect(await screen.findByText('¿Borrar esta página?')).toBeInTheDocument();

    const popover = await screen.findByRole('tooltip');
    await user.click(within(popover).getByRole('button', { name: 'Borrar' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'DELETE' && c.url === '/api/admin/pages/7')).toBe(true);
    });
    expect(await screen.findByText('Página eliminada')).toBeInTheDocument();
  });

  it('la caja de búsqueda por título envía q= al backend', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    renderList();

    await screen.findByText('Sobre nosotros');
    const search = await screen.findByPlaceholderText('Filtrar por título');
    await user.type(search, 'sobre');
    await user.keyboard('{Enter}');

    await waitFor(() => {
      expect(
        calls.some(
          (c) =>
            c.method === 'GET' &&
            /\/api\/admin\/pages\?/.test(c.url) &&
            c.url.includes('q=sobre'),
        ),
      ).toBe(true);
    });
  });

  it('muestra la fecha (updated_at) y la acción Mostrar en las publicadas', async () => {
    setupUser();
    setupFetch();
    renderList();

    await screen.findByText('Sobre nosotros');
    // updated_at '2026-01-01 00:00:00' → 01/01/2026 (es-ES).
    expect(screen.getByText('01/01/2026')).toBeInTheDocument();
    // Acción Mostrar (published) → enlace a la URL pública.
    const mostrar = screen.getByRole('link', { name: 'Mostrar Sobre nosotros' });
    const expected = import.meta.env.DEV
      ? 'http://127.0.0.1:8080/sobre-nosotros/'
      : '/sobre-nosotros/';
    expect(mostrar).toHaveAttribute('href', expected);
    expect(mostrar).toHaveAttribute('target', '_blank');
  });

  it('una página no publicada no ofrece la acción Mostrar', async () => {
    setupUser();
    setupFetch({ pages: [makePage({ status: 'draft' })] });
    renderList();

    await screen.findByText('Sobre nosotros');
    expect(
      screen.queryByRole('link', { name: 'Mostrar Sobre nosotros' }),
    ).not.toBeInTheDocument();
  });

  it('ya no muestra la descripción «Gestiona las páginas estáticas del sitio»', async () => {
    setupUser();
    setupFetch();
    renderList();

    await screen.findByText('Sobre nosotros');
    expect(
      screen.queryByText('Gestiona las páginas estáticas del sitio'),
    ).not.toBeInTheDocument();
  });
});
