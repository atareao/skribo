import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import { setupUser } from '../test-utils/user';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryRouter, RouterProvider } from 'react-router-dom';
import { SeriesDetail } from './SeriesDetail';
import { renderWithProviders } from '../test/renderWithProviders';
import type { Episode, Series } from '../types/content';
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

function makeEpisode(overrides: Partial<Episode> = {}): Episode {
  return {
    id: 101,
    series_id: SERIES_ID,
    number: 1,
    season: 1,
    slug: 'episodio-1',
    title: 'Episodio uno',
    content_md: '# Test',
    content_html: '<p>Test</p>',
    excerpt: null,
    seo_title: null,
    seo_description: null,
    seo_json_ld: null,
    status: 'draft',
    published_at: null,
    scheduled_at: null,
    meta: {},
    sort_order: 0,
    created_at: '2026-12-01T10:00:00Z',
    updated_at: '2026-12-01T10:00:00Z',
    ...overrides,
  } as Episode;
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

function setupFetch(
  series: Series = makeSeries(),
  episodes: Episode[] = [],
  total?: number,
) {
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
    // GET /api/admin/series/:id (antes del check de /episodes: la ruta del
    // listado también contiene '/episodes' en la query string).
    if (method === 'GET' && /^\/api\/admin\/series\/[^/?]+$/.test(url)) {
      return jsonResponse(series);
    }
    // GET /api/admin/series/:id/episodes
    if (method === 'GET' && url.includes('/episodes')) {
      return jsonResponse({
        items: episodes,
        total: total ?? episodes.length,
        limit: 10,
        offset: 0,
      });
    }
    // PUT /api/admin/series/:id
    if (method === 'PUT' && /^\/api\/admin\/series\/[^/?]+$/.test(url)) {
      return jsonResponse({ ...series, ...(body as Partial<Series>) });
    }
    // DELETE /api/admin/series/:id
    if (method === 'DELETE' && /^\/api\/admin\/series\/[^/?]+$/.test(url)) {
      return jsonResponse({ ok: true });
    }
    // POST /api/admin/episodes/:id/publish
    if (method === 'POST' && /\/api\/admin\/episodes\/[^/?]+\/publish$/.test(url)) {
      return jsonResponse({ ...makeEpisode(), status: 'published' });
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

describe('SeriesDetail: acciones Mostrar y Archivar (#117/#125)', () => {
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

  it('la acción Archivar con Popconfirm llama a DELETE y navega a la lista (#125)', async () => {
    const user = setupUser();
    const { calls } = setupFetch(makeSeries({ status: 'draft' }));
    await loadDetail();

    // Botón de la página (aria-label "Archivar") → abre el Popconfirm.
    const archiveButton = screen.getByRole('button', { name: 'Archivar' });
    await user.click(archiveButton);
    // Confirmar dentro del Popconfirm (okText "Archivar").
    const popconfirm = await screen.findByRole('tooltip');
    const okButton = within(popconfirm).getByRole('button', { name: /^archivar$/i });
    await user.click(okButton);

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'DELETE' && c.url === `/api/admin/series/${SERIES_ID}`)).toBe(true);
    });
    // Tras archivar, navega a la lista de series.
    expect(await screen.findByText('Lista de series')).toBeInTheDocument();
  });
});

describe('SeriesDetail: pestaña Episodios paginada (#120)', () => {
  /** Episodios de prueba: 12 en dos temporadas. */
  function twelveEpisodes(): Episode[] {
    const eps: Episode[] = [];
    let id = 1;
    for (const [season, count] of [[1, 7], [2, 5]] as const) {
      for (let number = 1; number <= count; number++) {
        eps.push(
          makeEpisode({
            id,
            season,
            number,
            title: `Episodio T${season}N${number}`,
            slug: `ep-t${season}-n${number}`,
          }),
        );
        id++;
      }
    }
    return eps;
  }

  async function openEpisodesTab(user: ReturnType<typeof setupUser>) {
    await user.click(screen.getByRole('tab', { name: /episodios/i }));
  }

  /** Abre los Collapse de temporada (SeasonEpisodeTable los renderiza colapsados). */
  async function openSeasons(user: ReturnType<typeof setupUser>) {
    const headers = await screen.findAllByText(/Temporada \d/);
    for (const h of headers) {
      await user.click(h.closest('.ant-collapse-header') as HTMLElement);
    }
  }

  it('pide limit=10&offset=0 y renderiza paginador con total', async () => {
    const user = setupUser();
    const episodes = twelveEpisodes();
    const { calls } = setupFetch(makeSeries(), episodes, 12);
    await loadDetail();

    await openEpisodesTab(user);

    await waitFor(() => {
      expect(
        calls.some(
          (c) =>
            c.method === 'GET' &&
            c.url.includes(`/api/admin/series/${SERIES_ID}/episodes`) &&
            c.url.includes('limit=10') &&
            c.url.includes('offset=0'),
        ),
      ).toBe(true);
    });
    // Paginador con total 12: dos páginas (12 episodios / 10 por página).
    // La página 1 está activa y existe la página 2.
    expect(await screen.findByLabelText('Página 1')).toBeInTheDocument();
    expect(screen.getByLabelText('Página 2')).toBeInTheDocument();
  });

  it('cambiar de página pide el nuevo offset al backend', async () => {
    const user = setupUser();
    const episodes = twelveEpisodes();
    const { calls } = setupFetch(makeSeries(), episodes, 12);
    await loadDetail();
    await openEpisodesTab(user);

    // Paginador: ir a la página 2.
    const page2 = await screen.findByLabelText('Página 2');
    await user.click(page2);

    await waitFor(() => {
      expect(
        calls.some(
          (c) =>
            c.method === 'GET' &&
            c.url.includes(`/api/admin/series/${SERIES_ID}/episodes`) &&
            c.url.includes('offset=10'),
        ),
      ).toBe(true);
    });
  });

  it('no existe el bloque «Publicar episodios (acción inline)»', async () => {
    const user = setupUser();
    const episodes = twelveEpisodes();
    setupFetch(makeSeries(), episodes, 12);
    await loadDetail();
    await openEpisodesTab(user);
    await openSeasons(user);

    await screen.findByText('Episodio T2N5');
    expect(screen.queryByText(/Publicar episodios \(acción inline\)/i)).not.toBeInTheDocument();
  });

  it('cada fila tiene acción Publicar; la de un publicado queda deshabilitada', async () => {
    const user = setupUser();
    const episodes = [
      makeEpisode({ id: 1, season: 1, number: 1, title: 'Borrador uno', status: 'draft' }),
      makeEpisode({
        id: 2,
        season: 1,
        number: 2,
        title: 'Ya publicado',
        status: 'published',
        published_at: '2026-12-02T10:00:00Z',
      }),
    ];
    setupFetch(makeSeries(), episodes, 2);
    await loadDetail();
    await openEpisodesTab(user);
    await openSeasons(user);

    await screen.findByText('Borrador uno');
    const publishButtons = screen.getAllByRole('button', { name: /^Publicar /i });
    expect(publishButtons.length).toBeGreaterThanOrEqual(1);
    // El episodio ya publicado no ofrece Publicar.
    const rowPublicado = screen
      .getByText('Ya publicado')
      .closest('tr') as HTMLElement;
    expect(within(rowPublicado).queryByRole('button', { name: /^Publicar /i })).toBeNull();
  });

  it('Publicar por fila llama a POST /api/admin/episodes/:id/publish', async () => {
    const user = setupUser();
    const episodes = [makeEpisode({ id: 77, season: 1, number: 1, title: 'Pendiente', status: 'draft' })];
    const { calls } = setupFetch(makeSeries(), episodes, 1);
    await loadDetail();
    await openEpisodesTab(user);
    await openSeasons(user);

    await screen.findByText('Pendiente');
    await user.click(screen.getByRole('button', { name: 'Publicar Pendiente' }));

    await waitFor(() => {
      expect(
        calls.some(
          (c) =>
            c.method === 'POST' &&
            c.url === `/api/admin/episodes/77/publish`,
        ),
      ).toBe(true);
    });
  });

  it('el filtro de búsqueda por título recarga con q=', async () => {
    const user = setupUser();
    const { calls } = setupFetch(makeSeries(), twelveEpisodes(), 12);
    await loadDetail();
    await openEpisodesTab(user);
    await openSeasons(user);

    await screen.findByText('Episodio T2N5');
    const search = screen.getByPlaceholderText(/buscar por título/i);
    await user.type(search, 'docker');
    // Disparar búsqueda (Enter).
    await user.keyboard('{Enter}');

    await waitFor(() => {
      expect(
        calls.some(
          (c) =>
            c.method === 'GET' &&
            c.url.includes(`/api/admin/series/${SERIES_ID}/episodes`) &&
            c.url.includes('q=docker'),
        ),
      ).toBe(true);
    });
  });
});
