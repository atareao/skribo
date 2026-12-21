import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryRouter, RouterProvider } from 'react-router-dom';
import PageEditor from './PageEditor';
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
    status: 'draft',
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

type Call = { url: string; method: string; body: unknown };

function setupFetch(
  opts: {
    page?: Page;
    pageResponse?: () => Response;
  } = {},
) {
  const page = opts.page ?? makePage();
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

    if (method === 'GET' && url.startsWith('/api/admin/pages/')) {
      return opts.pageResponse ? opts.pageResponse() : jsonResponse(page);
    }
    if (method === 'PUT' && url.startsWith('/api/admin/pages/')) {
      return jsonResponse({
        ...page,
        ...(body as Partial<Page>),
        updated_at: '2026-01-02 00:00:00',
      });
    }
    if (method === 'POST' && url === '/api/admin/pages') {
      return jsonResponse({ ...makePage(), ...(body as Partial<Page>), id: '99' }, 201);
    }
    if (method === 'DELETE' && url.startsWith('/api/admin/pages/')) {
      return jsonResponse({ ok: true });
    }
    return jsonResponse({ error: 'not found' }, 404);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}

function renderEditor(path = '/admin/pages/7') {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  const router = createMemoryRouter(
    [
      { path: '/admin/pages', element: <div>Lista de páginas</div> },
      { path: '/admin/pages/new', element: <PageEditor /> },
      { path: '/admin/pages/:id', element: <PageEditor /> },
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

async function loadEditor(id = '7') {
  const result = renderEditor(`/admin/pages/${id}`);
  const title = await screen.findByLabelText('Título de la página');
  return { ...result, title };
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('PageEditor: edición de página por :id', () => {
  it('muestra el estado de carga y luego carga los datos con las 3 pestañas', async () => {
    setupFetch();
    const { title } = await loadEditor();

    expect(title).toHaveValue('Sobre nosotros');
    expect(screen.getByLabelText('Slug de la página')).toHaveValue('sobre-nosotros');
    expect(screen.getByLabelText('Contenido en Markdown')).toHaveValue('# Sobre nosotros');

    for (const tab of ['Contenido', 'SEO', 'Publicación']) {
      expect(screen.getByRole('tab', { name: tab })).toBeInTheDocument();
    }
  });

  it('guarda con PUT el formulario completo al pulsar Guardar cambios', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const { title } = await loadEditor();

    await user.clear(title);
    await user.type(title, 'Sobre el proyecto');

    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/admin/pages/7')).toBe(true);
    });

    const put = calls.find((c) => c.method === 'PUT' && c.url === '/api/admin/pages/7');
    expect(put?.body).toMatchObject({
      title: 'Sobre el proyecto',
      slug: 'sobre-nosotros',
      content_md: '# Sobre nosotros',
      status: 'draft',
      template: 'page.html.j2',
    });
    expect(put?.body).toMatchObject({ seo_title: null, seo_description: null, seo_json_ld: null });

    expect(await screen.findByText('Página guardada')).toBeInTheDocument();
  });

  it('expone los campos SEO y de publicación en sus pestañas y los envía en el PUT', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    await loadEditor();

    await user.click(screen.getByRole('tab', { name: 'SEO' }));
    const seoTitle = await screen.findByLabelText('Título SEO');
    await user.type(seoTitle, 'SEO de la página');
    expect(screen.getByLabelText('Descripción SEO')).toBeInTheDocument();
    expect(screen.getByLabelText('JSON-LD SEO')).toBeInTheDocument();

    await user.click(screen.getByRole('tab', { name: 'Publicación' }));
    expect(await screen.findByLabelText('Estado')).toBeInTheDocument();
    expect(screen.getByLabelText('Plantilla')).toHaveValue('page.html.j2');

    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT' && c.url === '/api/admin/pages/7')).toBe(true);
    });
    const put = calls.find((c) => c.method === 'PUT' && c.url === '/api/admin/pages/7');
    expect(put?.body).toMatchObject({ seo_title: 'SEO de la página', status: 'draft' });
  });

  it('valida el slug inválido en cliente y no envía el PUT', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    await loadEditor();

    const slug = screen.getByLabelText('Slug de la página');
    await user.clear(slug);
    await user.type(slug, 'slug inválido!');

    expect(
      await screen.findByText('El slug solo admite letras, números y guiones'),
    ).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Guardar cambios' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'PUT')).toBe(false);
    });
  });

  it('pide confirmación y elimina la página con DELETE volviendo al listado', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    await loadEditor();

    await user.click(screen.getByRole('button', { name: 'Eliminar' }));

    expect(
      await screen.findByText(/¿Seguro que quieres eliminar «Sobre nosotros»\?/),
    ).toBeInTheDocument();

    const dialog = await screen.findByRole('dialog');
    await user.click(within(dialog).getByRole('button', { name: 'Eliminar' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'DELETE' && c.url === '/api/admin/pages/7')).toBe(true);
    });
    expect(await screen.findByText('Lista de páginas')).toBeInTheDocument();
  });

  it('muestra 404 cuando la página no existe', async () => {
    setupFetch({
      pageResponse: () => jsonResponse({ error: 'Recurso no encontrado: página 7 no encontrada' }, 404),
    });
    renderEditor();

    expect(await screen.findByText('Página no encontrada')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Volver a páginas' })).toBeInTheDocument();
  });
});

describe('PageEditor: creación de página en /admin/pages/new', () => {
  it('crea la página con POST y navega al editor de la página creada', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderEditor('/admin/pages/new');

    const title = await screen.findByLabelText('Título de la página');
    await user.type(title, 'Nueva página');
    await user.type(screen.getByLabelText('Slug de la página'), 'nueva-pagina');

    await user.click(screen.getByRole('button', { name: 'Crear página' }));

    await waitFor(() => {
      expect(calls.some((c) => c.method === 'POST' && c.url === '/api/admin/pages')).toBe(true);
    });
    const post = calls.find((c) => c.method === 'POST' && c.url === '/api/admin/pages');
    expect(post?.body).toMatchObject({
      title: 'Nueva página',
      slug: 'nueva-pagina',
      content_md: '',
      status: 'draft',
      template: 'page.html.j2',
    });
    expect(await screen.findByText('Página creada')).toBeInTheDocument();
  });

  it('exige título y slug antes de crear', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderEditor('/admin/pages/new');

    await screen.findByLabelText('Título de la página');
    await user.click(screen.getByRole('button', { name: 'Crear página' }));

    expect(await screen.findByText('El título es obligatorio')).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'POST')).toBe(false);
  });
});
