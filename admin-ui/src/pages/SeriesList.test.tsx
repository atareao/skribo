import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import { setupUser } from '../test-utils/user';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryRouter, RouterProvider, useParams } from 'react-router-dom';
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
    // GET /api/admin/series (listado)
    if (method === 'GET' && /^\/api\/admin\/series\?/.test(url)) {
      return jsonResponse({ items: [series], total: 1, limit: 20, offset: 0 });
    }
    // POST /api/admin/series
    if (method === 'POST' && url === '/api/admin/series') {
      const record = body as Record<string, unknown>;
      return jsonResponse({ ...makeSeries(), id: 99, ...record });
    }
    // DELETE /api/admin/series/:id
    if (method === 'DELETE' && /^\/api\/admin\/series\/[^/?]+$/.test(url)) {
      return jsonResponse({ ok: true });
    }
    return jsonResponse({ error: 'not found' }, 404);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}

function SeriesDetailStub() {
  const { slug } = useParams<{ slug: string }>();
  return <div>Detalle de serie: {slug}</div>;
}

function renderList() {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  const router = createMemoryRouter(
    [
      { path: '/admin/series', element: <SeriesList /> },
      { path: '/admin/series/:slug', element: <SeriesDetailStub /> },
    ],
    { initialEntries: ['/admin/series'] },
  );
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

describe('SeriesList: filtros (#117)', () => {
  it('el filtro de tipo solo ofrece post, podcast y show (sin Lección ni Newsletter)', async () => {
    const user = setupUser();
    setupFetch();
    renderList();

    await user.click(await screen.findByLabelText('Filtrar por tipo'));
    const dropdown = await openDropdown();
    const names = dropdownOptionNames(dropdown);

    expect(names).toContain('Todos los tipos');
    expect(names).toContain('Artículos');
    expect(names).toContain('Podcast');
    expect(names).toContain('Vídeo');
    expect(names).not.toContain('Lección');
    expect(names).not.toContain('Newsletter');
  });

  it('el filtro de estado ofrece draft/published/archived y envía status=published al backend', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    renderList();

    await user.click(await screen.findByLabelText('Filtrar por estado'));
    const dropdown = await openDropdown();
    const names = dropdownOptionNames(dropdown);

    expect(names).toContain('Todos los estados');
    expect(names).toContain('Borrador');
    expect(names).toContain('Publicado');
    expect(names).toContain('Archivado');
    expect(names).not.toContain('Activa');

    // Seleccionar "Publicado" → el hook recarga la query con status=published.
    await user.click(within(dropdown).getByTitle('Publicado'));

    await waitFor(() => {
      expect(
        calls.some(
          (c) => c.method === 'GET' && /\/api\/admin\/series\?/.test(c.url) && c.url.includes('status=published'),
        ),
      ).toBe(true);
    });
  });
});

describe('SeriesList: acciones de fila (#117)', () => {
  it('la fila no tiene link; Editar navega a /admin/series/:slug', async () => {
    const user = setupUser();
    setupFetch(makeSeries({ id: 7, slug: 'mi-serie', title: 'Mi serie', status: 'published' }));
    renderList();

    await screen.findByText('Mi serie');

    // El título no es un enlace ni un botón de navegación.
    const titleCell = screen.getByText('Mi serie').closest('td');
    expect(titleCell).not.toHaveStyle({ cursor: 'pointer' });
    expect(within(titleCell as HTMLElement).queryByRole('link')).not.toBeInTheDocument();

    // Editar navega al detalle por slug.
    await user.click(screen.getByRole('button', { name: 'Editar Mi serie' }));
    expect(await screen.findByText('Detalle de serie: mi-serie')).toBeInTheDocument();
  });

  it('el botón Mostrar abre la URL pública /<slug>/ en pestaña nueva', async () => {
    setupUser();
    setupFetch(makeSeries({ slug: 'mi-serie', title: 'Mi serie', status: 'published' }));
    renderList();

    await screen.findByText('Mi serie');

    const show = screen.getByRole('link', { name: 'Mostrar Mi serie' });
    const expected = import.meta.env.DEV ? 'http://127.0.0.1:8080/mi-serie/' : '/mi-serie/';
    expect(show).toHaveAttribute('href', expected);
    expect(show).toHaveAttribute('target', '_blank');
  });

  it('una serie no publicada no ofrece el botón Mostrar', async () => {
    setupUser();
    setupFetch(makeSeries({ slug: 'borrador', title: 'Serie borrador', status: 'draft' }));
    renderList();

    await screen.findByText('Serie borrador');
    expect(screen.queryByRole('link', { name: 'Mostrar Serie borrador' })).not.toBeInTheDocument();
  });

  it('Archivar con Popconfirm llama a DELETE /api/admin/series/:id (soft delete #125)', async () => {
    const user = setupUser();
    const { calls } = setupFetch(makeSeries({ id: 5, slug: 'a-archivar', title: 'A archivar', status: 'draft' }));
    renderList();

    await screen.findByText('A archivar');

    await user.click(screen.getByRole('button', { name: 'Archivar A archivar' }));
    // Popconfirm abierto → confirmar.
    const confirm = await screen.findByRole('button', { name: 'Archivar' });
    await user.click(confirm);

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'DELETE' && c.url === '/api/admin/series/5')).toBe(true);
    });
  });
});

describe('SeriesList: vista de series (series-list-view)', () => {
  it('no muestra la descripción de gestión', async () => {
    setupUser();
    setupFetch();
    renderList();

    await screen.findByText('Serie existente');
    expect(screen.queryByText(/Gestiona las series de contenido/)).not.toBeInTheDocument();
  });

  it('la caja de búsqueda por título envía q= al backend', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    renderList();

    const search = await screen.findByPlaceholderText('Filtrar por título');
    await user.type(search, 'docker');
    await user.keyboard('{Enter}');

    await waitFor(() => {
      expect(
        calls.some(
          (c) =>
            c.method === 'GET' &&
            /\/api\/admin\/series\?/.test(c.url) &&
            c.url.includes('q=docker'),
        ),
      ).toBe(true);
    });
  });

  it('muestra el número de episodios y la fecha del último episodio', async () => {
    setupUser();
    setupFetch(makeSeries({ episodes_count: 3, last_episode_at: '2026-06-15 00:00:00' }));
    renderList();

    await screen.findByText('Serie existente');
    expect(screen.getByText('3')).toBeInTheDocument();
    expect(screen.getByText('15/06/2026')).toBeInTheDocument();
  });
});