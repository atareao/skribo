import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import { setupUser } from '../test-utils/user';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryRouter, RouterProvider } from 'react-router-dom';
import { SeriesDetail } from './SeriesDetail';
import { renderWithProviders } from '../test/renderWithProviders';
import type { Series } from '../types/content';
import type { TemplateSummary } from '../types/templates';

const SERIES_ID = 42;

function makeSeries(overrides: Partial<Series> = {}): Series {
  return {
    id: SERIES_ID,
    slug: 'mi-serie',
    type: 'podcast',
    title: 'Mi serie',
    description: null,
    description_html: null,
    cover_image: null,
    seo_title: null,
    seo_description: null,
    seo_json_ld: null,
    intro_content_md: '',
    intro_content_html: null,
    allow_comments_on_intro: true,
    default_season: 1,
    template: 'series.html',
    episode_template: null,
    status: 'published',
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

function setupFetch(series: Series = makeSeries()) {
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
    // GET /api/admin/series/:id
    if (method === 'GET' && /^\/api\/admin\/series\/[^/?]+$/.test(url)) {
      return jsonResponse(series);
    }
    // PUT /api/admin/series/:id
    if (method === 'PUT' && /^\/api\/admin\/series\/[^/?]+$/.test(url)) {
      return jsonResponse({ ...series, ...(body as Partial<Series>) });
    }
    // DELETE /api/admin/series/:id
    if (method === 'DELETE' && /^\/api\/admin\/series\/[^/?]+$/.test(url)) {
      return jsonResponse({ ok: true });
    }
    // GET /api/admin/series/:id/episodes
    if (method === 'GET' && url.includes('/episodes')) {
      return jsonResponse({ items: [], total: 0, limit: 200, offset: 0 });
    }
    // GET /api/admin/comments...
    if (method === 'GET' && url.startsWith('/api/admin/comments')) {
      return jsonResponse({ items: [], total: 0, page: 1, per_page: 100 });
    }
    return jsonResponse({ error: 'not found' }, 404);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}

function renderDetail(seriesId = String(SERIES_ID)) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  const router = createMemoryRouter(
    [
      { path: '/admin/series', element: <div>Lista de series</div> },
      { path: '/admin/series/:id', element: <SeriesDetail /> },
    ],
    { initialEntries: [`/admin/series/${seriesId}`] },
  );
  const utils = renderWithProviders(
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return { ...utils, router };
}

async function loadDetail(seriesId = String(SERIES_ID)) {
  const result = renderDetail(seriesId);
  await screen.findByLabelText('Plantilla de la landing');
  return result;
}

/** Abre un Select de plantilla y devuelve el contenedor del dropdown. */
async function openSelect(user: ReturnType<typeof setupUser>, label: string) {
  await user.click(screen.getByLabelText(label));
  // El dropdown se renderiza en portal; esperar a que exista antes de operar.
  const dropdown = await screen.findByRole('listbox').then((el) => el.parentElement as HTMLElement);
  await waitFor(() => {
    expect(dropdown.querySelectorAll('.ant-select-item-option').length).toBeGreaterThan(0);
  });
  return dropdown;
}

/** Selecciona una opción de un Select de plantilla por su nombre visible. */
async function selectOption(user: ReturnType<typeof setupUser>, label: string, optionName: string) {
  const dropdown = await openSelect(user, label);
  // El listbox oculto de rc-select solo virtualiza las opciones visibles;
  // los items reales del dropdown (.ant-select-item-option) son estables.
  const item = Array.from(dropdown.querySelectorAll<HTMLElement>('.ant-select-item-option')).find(
    (el) => el.getAttribute('title') === optionName,
  );
  if (!item) {
    throw new Error(`Opción "${optionName}" no encontrada en el dropdown de "${label}"`);
  }
  await user.click(item);
  // Cerrar el dropdown y esperar a que el valor se refleje en el select.
  await waitFor(() => {
    expect(screen.getByLabelText(label)).not.toHaveAttribute('aria-expanded', 'true');
  });
}

/** Nombres de las opciones reales del dropdown de un Select de plantilla. */
function dropdownOptionNames(dropdown: HTMLElement): string[] {
  return Array.from(dropdown.querySelectorAll<HTMLElement>('.ant-select-item-option')).map(
    (el) => el.getAttribute('title') ?? '',
  );
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('SeriesDetail: selects de plantilla', () => {
  it('renderiza los dos selects de plantilla con sus etiquetas', async () => {
    setupFetch();
    await loadDetail();

    expect(screen.getByLabelText('Plantilla de la landing')).toBeInTheDocument();
    expect(screen.getByLabelText('Plantilla por defecto de episodios')).toBeInTheDocument();
  });

  it('el select de landing solo ofrece plantillas selectable_series', async () => {
    const user = setupUser();
    setupFetch();
    await loadDetail();

    const dropdown = await openSelect(user, 'Plantilla de la landing');
    const names = dropdownOptionNames(dropdown);

    expect(names).toContain('series.html');
    expect(names).toContain('landing.html');
    expect(names).not.toContain('post.html');
    expect(names).not.toContain('episode.html');
  });

  it('el select de episodios incluye Automática y plantillas selectable, sin series/episode', async () => {
    const user = setupUser();
    setupFetch();
    await loadDetail();

    const dropdown = await openSelect(user, 'Plantilla por defecto de episodios');
    const names = dropdownOptionNames(dropdown);

    expect(names).toContain('Automática por tipo de serie');
    for (const name of ['post.html', 'podcast.html', 'show.html', 'detail.html', 'landing.html']) {
      expect(names).toContain(name);
    }
    expect(names).not.toContain('series.html');
    expect(names).not.toContain('episode.html');
  });

  it('guarda con PUT los valores elegidos de ambos selectores', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    await loadDetail();

    // Landing -> landing.html
    await selectOption(user, 'Plantilla de la landing', 'landing.html');

    // Episodios -> detail.html
    await selectOption(user, 'Plantilla por defecto de episodios', 'detail.html');

    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT' && c.url === `/api/admin/series/${SERIES_ID}`)).toBe(true);
    });
    const put = calls.find((c) => c.method === 'PUT' && c.url === `/api/admin/series/${SERIES_ID}`);
    expect(put?.body).toMatchObject({
      template: 'landing.html',
      episode_template: 'detail.html',
    });
  });

  it('guarda con PUT episode_template null al elegir Automática por tipo de serie', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    await loadDetail();

    // Episodios -> detail.html y guardamos (primera llamada PUT).
    await selectOption(user, 'Plantilla por defecto de episodios', 'detail.html');
    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));
    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT' && c.url === `/api/admin/series/${SERIES_ID}`)).toBe(true);
    });

    // Episodios -> Automática y guardamos de nuevo.
    await selectOption(user, 'Plantilla por defecto de episodios', 'Automática por tipo de serie');
    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      const puts = calls.filter((c) => c.method === 'PUT' && c.url === `/api/admin/series/${SERIES_ID}`);
      expect(puts.length).toBeGreaterThanOrEqual(2);
      expect(puts[puts.length - 1]?.body).toMatchObject({ episode_template: null });
    });
  });
});

describe('SeriesDetail: acciones Mostrar y Borrar (#117)', () => {
  it('existe la acción Mostrar con enlace a la URL pública /<slug>/', async () => {
    setupFetch(makeSeries({ slug: 'mi-serie', status: 'published' }));
    await loadDetail();

    const show = screen.getByRole('link', { name: /mostrar/i });
    const expected = import.meta.env.DEV ? 'http://127.0.0.1:8080/mi-serie/' : '/mi-serie/';
    expect(show).toHaveAttribute('href', expected);
    expect(show).toHaveAttribute('target', '_blank');
  });

  it('una serie no publicada no ofrece la acción Mostrar', async () => {
    setupFetch(makeSeries({ slug: 'borrador', status: 'draft' }));
    await loadDetail();

    expect(screen.queryByRole('link', { name: /mostrar/i })).not.toBeInTheDocument();
  });

  it('la acción Borrar con Popconfirm llama a DELETE y navega a la lista', async () => {
    const user = setupUser();
    const { calls } = setupFetch(makeSeries({ status: 'draft' }));
    await loadDetail();

    // Botón de la página (aria-label "Borrar") → abre el Popconfirm.
    const deleteButton = screen.getByRole('button', { name: 'Borrar' });
    await user.click(deleteButton);
    // Confirmar dentro del Popconfirm (okText "Borrar").
    const popconfirm = await screen.findByRole('tooltip');
    const okButton = within(popconfirm).getByRole('button', { name: /^borrar$/i });
    await user.click(okButton);

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'DELETE' && c.url === `/api/admin/series/${SERIES_ID}`)).toBe(true);
    });
    // Tras borrar, navega a la lista de series.
    expect(await screen.findByText('Lista de series')).toBeInTheDocument();
  });
});
