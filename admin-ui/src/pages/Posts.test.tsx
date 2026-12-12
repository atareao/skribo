import { afterEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ConfigProvider } from 'antd';
import { MemoryRouter } from 'react-router-dom';
import Posts from './Posts';

type PostItem = {
  id: string;
  slug: string;
  post_type: 'post' | 'page' | 'tutorial' | 'chapter' | 'podcast' | 'software' | 'note';
  title: string;
  summary: string | null;
  content_md: string;
  content_html: string;
  status: 'draft' | 'published' | 'archived';
  visibility: 'public' | 'private' | 'password';
  password_hash: string | null;
  published_at: string | null;
  created_at: string;
  updated_at: string;
  tutorial_id: string | null;
  chapter_order: number;
};

function makePost(overrides: Partial<PostItem> = {}): PostItem {
  return {
    id: '1',
    slug: 'post-1',
    post_type: 'post',
    title: 'Post 1',
    summary: null,
    content_md: '# Post 1',
    content_html: '<p>Post 1</p>',
    status: 'published',
    visibility: 'public',
    password_hash: null,
    published_at: '2024-01-01',
    created_at: '2024-01-01',
    updated_at: '2024-01-01',
    tutorial_id: null,
    chapter_order: 0,
    ...overrides,
  };
}

function mockFetchOk(body: unknown) {
  return vi.fn().mockResolvedValue({
    ok: true,
    status: 200,
    json: async () => body,
  } as Response);
}

function renderPosts(initialEntry = '/admin/posts') {
  return render(
    <MemoryRouter initialEntries={[initialEntry]}>
      <Posts />
    </MemoryRouter>,
  );
}

const SPACING_TOKENS = { marginLG: 23, margin: 17, marginXS: 5 };

function renderPostsWithTheme(initialEntry = '/admin/posts') {
  return render(
    <ConfigProvider theme={{ token: SPACING_TOKENS }}>
      <MemoryRouter initialEntries={[initialEntry]}>
        <Posts />
      </MemoryRouter>
    </ConfigProvider>,
  );
}

afterEach(() => {
  vi.clearAllMocks();
  vi.useRealTimers();
});

describe('Posts listing', () => {
  it('carga posts con limit/offset por defecto y muestra el total real', async () => {
    const fetchMock = mockFetchOk({
      items: [makePost({ id: 'a', title: 'Hola' })],
      total: 42,
      limit: 10,
      offset: 0,
    });
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts');

    expect(await screen.findByText('Hola')).toBeInTheDocument();

    expect(fetchMock).toHaveBeenCalledTimes(1);
    const [url, init] = fetchMock.mock.calls[0] as [string, RequestInit];
    expect(url).toContain('/api/admin/posts?');
    expect(url).toContain('limit=10');
    expect(url).toContain('offset=0');
    expect(url).not.toContain('search=');
    expect(url).not.toContain('/api/admin/search');
    expect((init.headers as Record<string, string>).Accept).toBe('application/json');

    // La paginación debe reflejar el total real (42), no offset+limit.
    // Ant Design renderiza los items de página como botones con el número.
    expect(await screen.findByRole('listitem', { name: '5' })).toBeInTheDocument();
  });

  it('aplica filtros por post_type y status desde la URL (combinados) y los pasa a la API', async () => {
    const fetchMock = mockFetchOk({
      items: [makePost({ id: 'b', title: 'Podcast filtrado', post_type: 'podcast', status: 'draft' })],
      total: 1,
      limit: 10,
      offset: 0,
    });
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts?post_type=podcast&status=draft');

    expect(await screen.findByText('Podcast filtrado')).toBeInTheDocument();

    expect(fetchMock).toHaveBeenCalledTimes(1);
    const [url] = fetchMock.mock.calls[0] as [string];
    expect(url).toContain('/api/admin/posts?');
    expect(url).toContain('post_type=podcast');
    expect(url).toContain('status=draft');
  });

  it('combina filtros al cambiar el tipo sin perder status ni q', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn().mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => ({
        items: [makePost({ id: 'c', title: 'Resultado' })],
        total: 1,
        limit: 10,
        offset: 0,
      }),
    } as Response);
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts?status=published&q=hola');

    expect(await screen.findByText('Resultado')).toBeInTheDocument();

    // La búsqueda activa debe haber llamado al endpoint de búsqueda
    const firstUrl = (fetchMock.mock.calls[0] as [string])[0];
    expect(firstUrl).toContain('/api/admin/search?');
    expect(firstUrl).toContain('q=hola');
    expect(firstUrl).toContain('status=published');

    // Cambiar tipo: debe conservar status y q
    const typeSelect = screen.getByLabelText('Filtrar por tipo');
    await user.click(typeSelect);
    // antd renderiza opciones en un portal
    const options = await screen.findAllByText('podcast');
    await user.click(options[options.length - 1]);

    await waitFor(() => {
      expect(fetchMock.mock.calls.length).toBeGreaterThan(1);
    });
    const lastUrl = (fetchMock.mock.calls[fetchMock.mock.calls.length - 1] as [string])[0];
    expect(lastUrl).toContain('/api/admin/search?');
    expect(lastUrl).toContain('q=hola');
    expect(lastUrl).toContain('status=published');
    expect(lastUrl).toContain('post_type=podcast');
  });

  it('usa el endpoint de búsqueda cuando hay q y no usa /api/admin/posts', async () => {
    const fetchMock = mockFetchOk({
      items: [makePost({ id: 'd', title: 'Encontrado' })],
      total: 1,
      limit: 10,
      offset: 0,
    });
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts?q=rust');

    expect(await screen.findByText('Encontrado')).toBeInTheDocument();

    expect(fetchMock).toHaveBeenCalledTimes(1);
    const [url] = fetchMock.mock.calls[0] as [string];
    expect(url).toContain('/api/admin/search?');
    expect(url).toContain('q=rust');
    expect(url).not.toContain('/api/admin/posts?');
  });

  it('al escribir en búsqueda aplica debounce y llama a /api/admin/search?q=', async () => {
    const user = userEvent.setup();
    const fetchMock = mockFetchOk({
      items: [makePost({ id: 'e', title: 'Base' })],
      total: 1,
      limit: 10,
      offset: 0,
    });
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts');
    expect(await screen.findByText('Base')).toBeInTheDocument();
    expect(fetchMock).toHaveBeenCalledTimes(1);

    const input = screen.getByPlaceholderText('Buscar posts...');
    await user.type(input, 'linux');

    // Antes del debounce no debe haber llamado a search
    const urlsBefore = fetchMock.mock.calls.map((c) => c[0] as string);
    expect(urlsBefore.some((u) => u.includes('/api/admin/search?'))).toBe(false);

    await waitFor(() => {
      const urls = fetchMock.mock.calls.map((c) => c[0] as string);
      expect(urls.some((u) => u.includes('/api/admin/search?') && u.includes('q=linux'))).toBe(true);
    }, { timeout: 2000 });
  });

  it('pide el offset correcto al cambiar de página y usa el total real', async () => {
    const user = userEvent.setup();
    const page1 = {
      items: [makePost({ id: 'p1', title: 'Página 1' })],
      total: 25,
      limit: 10,
      offset: 0,
    };
    const page3 = {
      items: [makePost({ id: 'p3', title: 'Página 3' })],
      total: 25,
      limit: 10,
      offset: 20,
    };
    const fetchMock = vi.fn().mockImplementation(async (input: RequestInfo) => {
      const url = String(input);
      const body = url.includes('offset=20') ? page3 : page1;
      return { ok: true, status: 200, json: async () => body } as Response;
    });
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts');
    expect(await screen.findByText('Página 1')).toBeInTheDocument();

    // Debe existir la página 3 porque total real es 25
    const page3Btn = await screen.findByRole('listitem', { name: '3' });
    await user.click(within(page3Btn).getByText('3'));

    expect(await screen.findByText('Página 3')).toBeInTheDocument();

    const lastUrl = (fetchMock.mock.calls[fetchMock.mock.calls.length - 1] as [string])[0];
    expect(lastUrl).toContain('offset=20');
    expect(lastUrl).toContain('limit=10');
  });

  it('muestra el estado vacío cuando no hay posts', async () => {
    const fetchMock = mockFetchOk({ items: [], total: 0, limit: 10, offset: 0 });
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts');

    expect(await screen.findByText('No hay posts que mostrar')).toBeInTheDocument();
  });

  it('mantiene los controles montados ante error y muestra el mensaje del backend', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: false,
      status: 400,
      text: async () => JSON.stringify({ error: 'boom interno' }),
    } as Response);
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts');

    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent('boom interno');
    // Los controles deben seguir montados
    expect(screen.getByPlaceholderText('Buscar posts...')).toBeInTheDocument();
    expect(screen.getByLabelText('Filtrar por tipo')).toBeInTheDocument();
    expect(screen.getByLabelText('Filtrar por estado')).toBeInTheDocument();
  });

  it('no aplica padding de página propio (el ritmo lo da el shell)', async () => {
    const fetchMock = mockFetchOk({ items: [], total: 0, limit: 10, offset: 0 });
    vi.stubGlobal('fetch', fetchMock);

    const { container } = renderPosts('/admin/posts');
    await screen.findByText('No hay posts que mostrar');

    const root = container.firstElementChild as HTMLElement;
    expect(root).not.toBeNull();
    // Sin padding inline propio: el shell (Content) ya aporta el ritmo.
    expect(root.style.padding).toBe('');
  });

  it('usa tokens del tema para las separaciones de cabecera/filtros (no valores hardcodeados)', async () => {
    const fetchMock = mockFetchOk({ items: [], total: 0, limit: 10, offset: 0 });
    vi.stubGlobal('fetch', fetchMock);

    // Tema de prueba con tokens SOBRESCRITOS: si el componente hardcodea px,
    // este test falla (los valores no coincidirán con 23/17/5).
    renderPostsWithTheme('/admin/posts');
    await screen.findByText('No hay posts que mostrar');

    const headerBlock = screen.getByTestId('posts-header');
    expect(headerBlock.style.marginBottom).toBe(`${SPACING_TOKENS.marginLG}px`);

    const filters = screen.getByTestId('posts-filters');
    // Separación buscador↔filtros desde marginXS (token), no pegados.
    expect(filters.style.marginTop).toBe(`${SPACING_TOKENS.marginXS}px`);
    expect(filters.style.marginBottom).toBe(`${SPACING_TOKENS.margin}px`);
    const gap = filters.style.gap || filters.style.columnGap;
    expect(gap).toBe(`${SPACING_TOKENS.marginXS}px`);
  });

  it('aplica marginTop tokenizado a la paginación', async () => {
    const fetchMock = mockFetchOk({
      items: [makePost({ id: 'p1', title: 'P1' })],
      total: 1,
      limit: 10,
      offset: 0,
    });
    vi.stubGlobal('fetch', fetchMock);

    const { container } = renderPostsWithTheme('/admin/posts');
    await screen.findByText('P1');

    const pagination = container.querySelector('.ant-pagination') as HTMLElement | null;
    expect(pagination).not.toBeNull();
    expect(pagination?.style.marginTop).toBe(`${SPACING_TOKENS.marginLG}px`);
  });

  it('aplica marginBottom tokenizado al alert de error', async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: false,
      status: 400,
      text: async () => JSON.stringify({ error: 'boom' }),
    } as Response);
    vi.stubGlobal('fetch', fetchMock);

    renderPostsWithTheme('/admin/posts');

    const alert = await screen.findByRole('alert');
    expect(alert.style.marginBottom).toBe(`${SPACING_TOKENS.margin}px`);
  });
});
