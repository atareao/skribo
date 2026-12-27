import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { setupUser } from '../test-utils/user';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryRouter, RouterProvider } from 'react-router-dom';
import EpisodeEditor from './EpisodeEditor';
import { renderWithProviders } from '../test/renderWithProviders';
import type { Episode, Series } from '../types/content';

function makeSeries(overrides: Partial<Series> = {}): Series {
  return {
    id: 10,
    slug: 'mi-podcast',
    type: 'podcast',
    title: 'Mi podcast',
    allow_comments_on_intro: true,
    default_season: 1,
    status: 'published',
    template: 'series.html',
    episode_template: null,
    ...overrides,
  };
}

function makeEpisode(overrides: Partial<Episode> = {}): Episode {
  return {
    id: 5,
    series_id: 10,
    number: 2,
    season: 1,
    slug: 'episodio-dos',
    title: 'Episodio dos',
    content_md: '# Hola mundo',
    content_html: '<h1>Hola mundo</h1>',
    excerpt: 'Resumen del episodio',
    seo_title: null,
    seo_description: null,
    seo_json_ld: null,
    status: 'draft',
    published_at: null,
    scheduled_at: null,
    meta: { audio: { url: 'https://example.com/a.mp3', duration: 120 } },
    sort_order: 0,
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

type Call = { url: string; method: string; body: unknown };

function setupFetch(
  opts: {
    episode?: Episode;
    episodeResponse?: () => Response;
    putResponse?: () => Response;
  } = {},
) {
  const episode = opts.episode ?? makeEpisode();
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

    if (method === 'GET' && url.startsWith('/api/admin/episodes/')) {
      return opts.episodeResponse ? opts.episodeResponse() : jsonResponse(episode);
    }
    if (method === 'GET' && url.startsWith('/api/admin/series')) {
      return jsonResponse({ items: [makeSeries()], total: 1, limit: 200, offset: 0 });
    }
    if (method === 'GET' && url.startsWith('/api/admin/templates')) {
      return jsonResponse({
        items: [
          {
            name: 'detail.html',
            modified: false,
            version: 1,
            updated_at: null,
            is_default: false,
            is_custom: false,
            selectable: true,
            selectable_series: false,
          },
          {
            name: 'post.html',
            modified: false,
            version: 1,
            updated_at: null,
            is_default: false,
            is_custom: false,
            selectable: true,
            selectable_series: false,
          },
          {
            name: 'series.html',
            modified: false,
            version: 1,
            updated_at: null,
            is_default: false,
            is_custom: false,
            selectable: false,
            selectable_series: true,
          },
          {
            name: 'episode.html',
            modified: false,
            version: 1,
            updated_at: null,
            is_default: false,
            is_custom: false,
            selectable: false,
            selectable_series: false,
          },
        ],
        total: 4,
        limit: 200,
        offset: 0,
      });
    }
    if (method === 'PUT' && url.startsWith('/api/admin/episodes/')) {
      if (opts.putResponse) {
        return opts.putResponse();
      }
      return jsonResponse({
        ...episode,
        ...(body as Partial<Episode>),
        updated_at: '2026-01-02 00:00:00',
      });
    }
    if (method === 'POST' && url.endsWith('/publish')) {
      return jsonResponse({
        ...episode,
        status: 'published',
        published_at: '2026-12-21T10:00:00Z',
        updated_at: '2026-01-02 00:00:00',
      });
    }
    if (method === 'DELETE' && url.startsWith('/api/admin/episodes/')) {
      return jsonResponse({ ok: true });
    }
    return jsonResponse({ error: 'not found' }, 404);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}

function renderEditor(episodeId = '5') {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  const router = createMemoryRouter(
    [
      { path: '/admin/episodes', element: <div>Lista de episodios</div> },
      { path: '/admin/episodes/:id', element: <EpisodeEditor /> },
    ],
    { initialEntries: [`/admin/episodes/${episodeId}`] },
  );
  const utils = renderWithProviders(
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return { ...utils, router };
}

async function loadEditor(episodeId = '5') {
  const result = renderEditor(episodeId);
  const title = await screen.findByLabelText('Título del episodio');
  return { ...result, title };
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('EpisodeEditor: edición de episodio por :id', () => {
  it('muestra el estado de carga y luego carga los datos con las 4 pestañas', async () => {
    setupFetch();
    const { title } = await loadEditor();

    expect(title).toHaveValue('Episodio dos');
    expect(screen.getByLabelText('Slug del episodio')).toHaveValue('episodio-dos');
    expect(screen.getByLabelText('Extracto del episodio')).toHaveValue('Resumen del episodio');
    expect(screen.getByLabelText('Contenido en Markdown')).toHaveValue('# Hola mundo');

    for (const tab of ['Contenido', 'Metadatos', 'SEO', 'Publicación']) {
      expect(screen.getByRole('tab', { name: tab })).toBeInTheDocument();
    }
  });

  it('muestra la pestaña Metadatos con la serie y el formulario de audio para podcast', async () => {
    const user = setupUser();
    setupFetch();
    await loadEditor();

    await user.click(screen.getByRole('tab', { name: 'Metadatos' }));

    expect(await screen.findByLabelText('Temporada')).toHaveValue('1');
    expect(screen.getByLabelText('Número de episodio')).toHaveValue('2');
    expect(await screen.findByLabelText('URL de audio')).toHaveValue('https://example.com/a.mp3');
    expect(screen.getByLabelText('Serie')).toBeInTheDocument();
  });

  it('guarda con PUT el formulario completo al pulsar Guardar cambios', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    const { title } = await loadEditor();

    await user.clear(title);
    await user.type(title, 'Episodio actualizado');
    const excerpt = screen.getByLabelText('Extracto del episodio');
    await user.clear(excerpt);
    await user.type(excerpt, 'Nuevo extracto');

    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5')).toBe(true);
    });

    const put = calls.find((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5');
    expect(put?.body).toMatchObject({
      title: 'Episodio actualizado',
      slug: 'episodio-dos',
      excerpt: 'Nuevo extracto',
      content_md: '# Hola mundo',
      status: 'draft',
      season: 1,
      number: 2,
    });
    const meta = (put?.body as { meta?: { audio?: { url?: string } } }).meta;
    expect(meta?.audio?.url).toBe('https://example.com/a.mp3');

    expect(await screen.findByText('Episodio guardado')).toBeInTheDocument();
  });

  it('valida el slug reservado en cliente y no envía el PUT', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    await loadEditor();

    const slug = screen.getByLabelText('Slug del episodio');
    await user.clear(slug);
    await user.type(slug, 'feed-extra');

    expect(
      await screen.findByText("El slug 'feed-extra' es reservado y no puede usarse"),
    ).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT')).toBe(false);
    });
  });

  it('pide confirmación y elimina el episodio con DELETE volviendo al listado', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    await loadEditor();

    await user.click(screen.getByRole('button', { name: 'Eliminar' }));

    expect(
      await screen.findByText(/¿Seguro que quieres eliminar «Episodio dos»\?/),
    ).toBeInTheDocument();

    const dialog = await screen.findByRole('dialog');
    await user.click(within(dialog).getByRole('button', { name: 'Eliminar' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'DELETE' && c.url === '/api/admin/episodes/5')).toBe(true);
    });
    expect(await screen.findByText('Lista de episodios')).toBeInTheDocument();
  });

  it('publica con el endpoint dedicado POST /publish', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    await loadEditor();

    await user.click(screen.getByRole('button', { name: 'Publicar ahora' }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'POST' && c.url === '/api/admin/episodes/5/publish'),
      ).toBe(true);
    });
    expect(await screen.findByText('Episodio publicado')).toBeInTheDocument();
  });

  it('publica usando el título cargado del episodio, no el estado inicial vacío', async () => {
    const user = setupUser();
    const { calls } = setupFetch();
    const { title } = await loadEditor();

    expect(title).toHaveValue('Episodio dos');

    await user.click(screen.getByRole('button', { name: 'Publicar ahora' }));

    expect(screen.queryByText('El título es obligatorio')).not.toBeInTheDocument();
    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'POST' && c.url === '/api/admin/episodes/5/publish'),
      ).toBe(true);
    });
  });

  it('muestra 404 cuando el episodio no existe', async () => {
    setupFetch({
      episodeResponse: () => jsonResponse({ error: 'episode 5 no encontrado' }, 404),
    });
    renderEditor();

    expect(await screen.findByText('Episodio no encontrado')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Volver a episodios' })).toBeInTheDocument();
  });

  it('expone los campos SEO y de publicación en sus pestañas', async () => {
    const user = setupUser();
    setupFetch();
    await loadEditor();

    await user.click(screen.getByRole('tab', { name: 'SEO' }));
    expect(await screen.findByLabelText('Título SEO')).toBeInTheDocument();
    expect(screen.getByLabelText('Descripción SEO')).toBeInTheDocument();
    expect(screen.getByLabelText('JSON-LD SEO')).toBeInTheDocument();

    await user.click(screen.getByRole('tab', { name: 'Publicación' }));
    expect(await screen.findByLabelText('Fecha de publicación')).toBeInTheDocument();
    expect(screen.getByLabelText('Estado')).toBeInTheDocument();
  });

  it('envía scheduled_at en ISO cuándo status=scheduled y hay fecha', async () => {
    const user = setupUser();
    // El episodio ya llega con status='scheduled' y scheduled_at fijado.
    // Al sincronizarse con useEffect, el form toma esos valores.
    // buildPayload() como status===scheduled enviará scheduled_at en ISO (con .000Z).
    const episodeWithScheduled = makeEpisode({
      status: 'scheduled',
      scheduled_at: '2026-12-25T10:00:00Z',
    });
    const { calls } = setupFetch({ episode: episodeWithScheduled });
    await loadEditor();

    // El form ya tiene status='scheduled' y scheduled_at cargado del episodio.
    // Solo hay que pulsar Guardar.
    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5')).toBe(true);
    });

    const put = calls.find((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5');
    // buildPayload con status===scheduled envía scheduled_at en ISO (dayjs añade .000Z)
    expect(put?.body).toMatchObject({
      status: 'scheduled',
    });
    // scheduled_at viene en ISO string desde toISOString()
    // dayjs toISOString() devuelve formato tipo 2026-12-25T10:00:00.000Z
    expect((put?.body as Record<string, unknown>).scheduled_at).toMatch(/\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?Z?/);
    expect(await screen.findByText('Episodio guardado')).toBeInTheDocument();
  });

  it('no envía scheduled_at (envía null) cuándo status !== scheduled', async () => {
    const user = setupUser();
    // Episodio con status 'draft' (el default). buildPayload envía scheduled_at: null
    // cuando status !== 'scheduled'.
    const episodeDraft = makeEpisode({ status: 'draft' });
    const { calls } = setupFetch({ episode: episodeDraft });
    await loadEditor();

    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5')).toBe(true);
    });

    const put = calls.find((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5');
    // status es 'draft' ≠ 'scheduled', así que scheduled_at debe ser null
    expect(put?.body).toMatchObject({
      status: 'draft',
      scheduled_at: null,
    });
    // findAllByText (async): el mensaje de éxito lo renderiza el holder
    // imperativo de antd fuera del act de RTL, así que una aserción
    // síncrona (getAllByText) corre la carrera con ese render.
    const byText = await screen.findAllByText('Episodio guardado')
    expect(byText.length).toBeGreaterThan(0)
    expect(byText[0]).toBeInTheDocument();
  });

  it('handleUnpublish dispara PUT con status: draft', async () => {
    const user = setupUser();
    const episodePublished = makeEpisode({ status: 'published' });
    const { calls } = setupFetch({ episode: episodePublished });
    await loadEditor();

    // Click en Despublicar
    await user.click(screen.getByRole('button', { name: 'Despublicar' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5')).toBe(true);
    });

    const put = calls.find((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5');
    // handleUnpublish hace: { ...buildPayload(form), status: 'draft' }
    // buildPayload con status draft envía scheduled_at: null,
    // pero el assert clave es que status sea 'draft'
    expect(put?.body).toMatchObject({
      status: 'draft',
    });
    // Mensaje de éxito de despublicar
    expect(await screen.findByText('Episodio despublicado (borrador)')).toBeInTheDocument();
  });

  it('muestra error 400 cuando status=scheduled sin scheduled_at', async () => {
    const user = setupUser();
    // Episodio programado pero sin fecha efectiva: el backend rechaza con 400.
    const episodeScheduledNoDate = makeEpisode({
      status: 'scheduled',
      scheduled_at: null,
    });
    const { calls } = setupFetch({
      episode: episodeScheduledNoDate,
      putResponse: () =>
        jsonResponse(
          { error: 'scheduled_at es obligatorio cuando el estado es Programado' },
          400,
        ),
    });
    await loadEditor();

    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5')).toBe(true);
    });

    const put = calls.find((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5');
    // buildPayload con status='scheduled' y scheduled_at=null envía scheduled_at: null
    expect(put?.body).toMatchObject({
      status: 'scheduled',
      scheduled_at: null,
    });

    // El catch de handleSave lanza message.error con err.message (cuerpo del 400)
    expect(await screen.findByText(/scheduled_at es obligatorio/)).toBeInTheDocument();
  });

  it('muestra el selector de plantilla con solo las seleccionables', async () => {
    setupFetch();
    await loadEditor();

    const select = await screen.findByRole('combobox', { name: /^plantilla$/i });
    expect(select).toBeInTheDocument();

    // Abre el desplegable y comprueba las opciones visibles.
    fireEvent.mouseDown(select);
    // AntD marca con title tanto el valor seleccionado como la opción del
    // desplegable: por eso findAllByTitle (puede haber ambos).
    expect((await screen.findAllByTitle('Automática (por defecto)')).length).toBeGreaterThan(0);
    expect(await screen.findByTitle('detail.html')).toBeInTheDocument();
    expect(await screen.findByTitle('post.html')).toBeInTheDocument();
    // No seleccionables: se filtran.
    expect(screen.queryByTitle('episode.html')).not.toBeInTheDocument();
    expect(screen.queryByTitle('series.html')).not.toBeInTheDocument();
  });

  it('editar episodio con template detail.html lo envía en el PUT', async () => {
    const user = setupUser();
    const { calls } = setupFetch({ episode: makeEpisode({ template: 'detail.html' }) });
    await loadEditor();

    // El selector refleja la plantilla cargada del episodio.
    expect(await screen.findByTitle('detail.html')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5')).toBe(true);
    });

    const put = calls.find((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5');
    expect(put?.body).toMatchObject({ template: 'detail.html' });
  });

  it('cambiar la plantilla a automática envía template null', async () => {
    const user = setupUser();
    const { calls } = setupFetch({ episode: makeEpisode({ template: 'detail.html' }) });
    await loadEditor();

    // Abre el selector y elige «Automática (por defecto)».
    const select = await screen.findByRole('combobox', { name: /^plantilla$/i });
    fireEvent.mouseDown(select);
    fireEvent.click(await screen.findByTitle('Automática (por defecto)'));

    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5')).toBe(true);
    });

    const put = calls.find((c) => c.method === 'PUT' && c.url === '/api/admin/episodes/5');
    expect(put?.body).toMatchObject({ template: null });
  });
});
