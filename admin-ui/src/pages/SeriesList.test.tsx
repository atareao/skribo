import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor } from '@testing-library/react';
import { setupUser } from '../test-utils/user';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryRouter, RouterProvider } from 'react-router-dom';
import { SeriesList } from './SeriesList';
import { renderWithProviders } from '../test/renderWithProviders';
import type { Series } from '../types/content';
import type { TemplateSummary } from '../types/templates';

function makeSeries(overrides: Partial<Series> = {}): Series {
  return {
    id: 1,
    slug: 'serie-existente',
    type: 'podcast',
    title: 'Serie existente',
    description: null,
    allow_comments_on_intro: true,
    default_season: 1,
    template: 'series.html',
    episode_template: null,
    status: 'active',
    sort_order: 0,
    ...overrides,
  };
}

/** Plantillas del mock: 12 embebidas + 1 ad-hoc `landing.html`. */
const TEMPLATES: TemplateSummary[] = [
  { name: '404.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: false, selectable_series: false },
  { name: 'base.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: false, selectable_series: false },
  { name: 'contact.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: false, selectable_series: false },
  { name: 'detail.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: true, selectable_series: false },
  { name: 'episode.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: false, selectable_series: false },
  { name: 'home.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: false, selectable_series: false },
  { name: 'page.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: false, selectable_series: false },
  { name: 'podcast.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: true, selectable_series: false },
  { name: 'post.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: true, selectable_series: false },
  { name: 'search.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: false, selectable_series: false },
  { name: 'series.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: false, selectable_series: true },
  { name: 'show.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: true, selectable_series: false },
  // Ad-hoc seleccionable para ambos selectores.
  { name: 'landing.html', modified: true, version: 1, updated_at: '2026-12-13T09:00:00Z', is_default: false, is_custom: true, selectable: true, selectable_series: true },
];

function jsonResponse(body: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    json: async () => body,
    text: async () => JSON.stringify(body),
  } as Response;
}

type Call = { url: string; method: string; body: unknown };

function setupFetch() {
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

    // GET /api/admin/templates?limit=200
    if (method === 'GET' && url.startsWith('/api/admin/templates')) {
      return jsonResponse({ items: TEMPLATES, total: TEMPLATES.length, limit: 200, offset: 0 });
    }
    // GET /api/admin/series (listado)
    if (method === 'GET' && /^\/api\/admin\/series\?/.test(url)) {
      return jsonResponse({ items: [makeSeries()], total: 1, limit: 20, offset: 0 });
    }
    // POST /api/admin/series
    if (method === 'POST' && url === '/api/admin/series') {
      const record = body as Record<string, unknown>;
      return jsonResponse({ ...makeSeries(), id: 99, ...record });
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
  const router = createMemoryRouter([{ path: '/admin/series', element: <SeriesList /> }], {
    initialEntries: ['/admin/series'],
  });
  return renderWithProviders(
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

/** Devuelve el contenedor del dropdown abierto de un Select de plantilla. */
async function openDropdown() {
  // El dropdown se renderiza en portal; esperar a que exista antes de operar.
  const dropdown = (await screen.findByRole('listbox')).parentElement as HTMLElement;
  await waitFor(() => {
    expect(dropdown.querySelectorAll('.ant-select-item-option').length).toBeGreaterThan(0);
  });
  return dropdown;
}

/** Nombres de las opciones reales del dropdown de un Select de plantilla. */
function dropdownOptionNames(dropdown: HTMLElement): string[] {
  return Array.from(dropdown.querySelectorAll<HTMLElement>('.ant-select-item-option')).map(
    (el) => el.getAttribute('title') ?? '',
  );
}

describe('SeriesList: modal de nueva serie con selects de plantilla', () => {
  it('el modal de crear incluye los dos selects de plantilla', async () => {
    const user = setupUser();
    setupFetch();
    renderList();

    await user.click(await screen.findByRole('button', { name: 'Nueva serie' }));

    expect(await screen.findByLabelText('Plantilla de la landing')).toBeInTheDocument();
    expect(screen.getByLabelText('Plantilla por defecto de episodios')).toBeInTheDocument();
  });

  it('el select de landing del modal solo ofrece plantillas selectable_series', async () => {
    const user = setupUser();
    setupFetch();
    renderList();

    await user.click(await screen.findByRole('button', { name: 'Nueva serie' }));
    await screen.findByLabelText('Plantilla de la landing');

    await user.click(screen.getByLabelText('Plantilla de la landing'));
    const dropdown = await openDropdown();
    const names = dropdownOptionNames(dropdown);

    expect(names).toContain('series.html');
    expect(names).toContain('landing.html');
    expect(names).not.toContain('post.html');
  });

  it('el select de episodios del modal incluye Automática y plantillas selectable', async () => {
    const user = setupUser();
    setupFetch();
    renderList();

    await user.click(await screen.findByRole('button', { name: 'Nueva serie' }));
    await screen.findByLabelText('Plantilla por defecto de episodios');

    await user.click(screen.getByLabelText('Plantilla por defecto de episodios'));
    const dropdown = await openDropdown();
    const names = dropdownOptionNames(dropdown);

    expect(names).toContain('Automática por tipo de serie');
    expect(names).toContain('post.html');
    expect(names).not.toContain('episode.html');
  });

  it('crear con los defaults envía template series.html y episode_template null', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    renderList();

    await user.click(await screen.findByRole('button', { name: 'Nueva serie' }));

    await user.type(screen.getByPlaceholderText('Nombre de la serie'), 'Serie nueva');
    await user.type(screen.getByPlaceholderText('mi-serie'), 'serie-nueva');

    await user.click(screen.getByRole('button', { name: 'Crear' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'POST' && c.url === '/api/admin/series')).toBe(true);
    });
    const post = calls.find((c) => c.method === 'POST' && c.url === '/api/admin/series');
    expect(post?.body).toMatchObject({
      title: 'Serie nueva',
      slug: 'serie-nueva',
      template: 'series.html',
      episode_template: null,
    });
  });
});
