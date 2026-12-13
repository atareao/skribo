import { afterEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ConfigProvider, message } from 'antd';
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

// En Vitest import.meta.env.DEV=true (verificado), así que «Mostrar» lleva el
// origen del backend 127.0.0.1:8080; en prod sería relativo ('').
const PUBLIC_URL_PREFIX = import.meta.env.DEV ? 'http://127.0.0.1:8080' : '';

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
  message.destroy();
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

  it('Mostrar enlaza a la URL pública por tipo y no aparece en capítulos', async () => {
    const fetchMock = mockFetchOk({
      items: [
        makePost({ id: '1', title: 'Post público', slug: 'hola-mundo', post_type: 'post', status: 'published', visibility: 'public' }),
        makePost({ id: '2', title: 'Página pública', slug: 'contacto', post_type: 'page', status: 'published', visibility: 'public' }),
        makePost({ id: '3', title: 'Capítulo uno', slug: 'capitulo-1', post_type: 'chapter', status: 'published', visibility: 'public' }),
      ],
      total: 3,
      limit: 10,
      offset: 0,
    });
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts');
    expect(await screen.findByText('Post público')).toBeInTheDocument();

    const showPost = screen.getByRole('link', { name: 'Mostrar Post público' });
    expect(showPost).toHaveAttribute('href', `${PUBLIC_URL_PREFIX}/post/hola-mundo/`);
    expect(showPost).toHaveAttribute('target', '_blank');

    const showPage = screen.getByRole('link', { name: 'Mostrar Página pública' });
    expect(showPage).toHaveAttribute('href', `${PUBLIC_URL_PREFIX}/page/contacto/`);
    expect(showPage).toHaveAttribute('target', '_blank');

    expect(screen.queryByRole('link', { name: 'Mostrar Capítulo uno' })).not.toBeInTheDocument();
    // Borrar sí existe para todos, incluidos capítulos.
    expect(screen.getByRole('button', { name: 'Borrar Capítulo uno' })).toBeInTheDocument();
  });

  it('no muestra Mostrar en posts draft o privados (solo publicado y público)', async () => {
    const fetchMock = mockFetchOk({
      items: [
        makePost({ id: '1', title: 'Borrador', slug: 'borrador', post_type: 'post', status: 'draft', visibility: 'public' }),
        makePost({ id: '2', title: 'Privado publicado', slug: 'privado', post_type: 'post', status: 'published', visibility: 'private' }),
        makePost({ id: '3', title: 'Publicado público', slug: 'visible', post_type: 'post', status: 'published', visibility: 'public' }),
      ],
      total: 3,
      limit: 10,
      offset: 0,
    });
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts');
    expect(await screen.findByText('Publicado público')).toBeInTheDocument();

    expect(screen.queryByRole('link', { name: 'Mostrar Borrador' })).not.toBeInTheDocument();
    expect(screen.queryByRole('link', { name: 'Mostrar Privado publicado' })).not.toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Mostrar Publicado público' })).toHaveAttribute('href', `${PUBLIC_URL_PREFIX}/post/visible/`);
  });

  it('Borrar pide confirmación, llama DELETE y refresca el listado', async () => {
    const user = userEvent.setup();
    let deleted = false;
    const fetchMock = vi.fn().mockImplementation(async (input: RequestInfo, init?: RequestInit) => {
      const url = String(input);
      if (init?.method === 'DELETE') {
        deleted = true;
        return { ok: true, status: 204, json: async () => ({}) } as Response;
      }
      void url;
      const items = deleted
        ? [makePost({ id: '2', title: 'Queda' })]
        : [
            makePost({ id: '1', title: 'A borrar' }),
            makePost({ id: '2', title: 'Queda' }),
          ];
      return {
        ok: true,
        status: 200,
        json: async () => ({ items, total: items.length, limit: 10, offset: 0 }),
      } as Response;
    });
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts');
    expect(await screen.findByText('A borrar')).toBeInTheDocument();
    const getCallsBefore = fetchMock.mock.calls.filter((c) => !c[1]?.method).length;

    await user.click(screen.getByRole('button', { name: 'Borrar A borrar' }));
    // Confirmación previa a la llamada DELETE.
    expect(
      fetchMock.mock.calls.some((c) => c[1]?.method === 'DELETE'),
    ).toBe(false);
    expect(await screen.findByText('¿Borrar este post?')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Borrar' }));

    await waitFor(() => {
      const deleteCall = fetchMock.mock.calls.find((c) => c[1]?.method === 'DELETE');
      expect(deleteCall).toBeDefined();
      expect(String(deleteCall![0])).toContain('/api/admin/posts/1');
    });

    // Refresco: nueva GET y el borrado desaparece de la tabla.
    await waitFor(() => {
      expect(fetchMock.mock.calls.filter((c) => !c[1]?.method).length).toBeGreaterThan(getCallsBefore);
      expect(screen.queryByText('A borrar')).not.toBeInTheDocument();
    });
    expect(screen.getByText('Queda')).toBeInTheDocument();
  });

  it('al borrar el último de una página >1 retrocede a la página anterior', async () => {
    const user = userEvent.setup();
    let deleted = false;
    const fetchMock = vi.fn().mockImplementation(async (input: RequestInfo, init?: RequestInit) => {
      const url = String(input);
      if (init?.method === 'DELETE') {
        deleted = true;
        return { ok: true, status: 204, json: async () => ({}) } as Response;
      }
      const offset = Number(new URLSearchParams(url.split('?')[1] ?? '').get('offset') ?? '0');
      if (offset > 0 && !deleted) {
        return {
          ok: true,
          status: 200,
          json: async () => ({
            items: [makePost({ id: '11', title: 'Último' })],
            total: 11,
            limit: 10,
            offset: 10,
          }),
        } as Response;
      }
      if (offset > 0 && deleted) {
        // La página anterior (offset=0) vuelve a mostrar el primer elemento.
        return {
          ok: true,
          status: 200,
          json: async () => ({
            items: [makePost({ id: '1', title: 'Primero' })],
            total: 10,
            limit: 10,
            offset: 0,
          }),
        } as Response;
      }
      return {
        ok: true,
        status: 200,
        json: async () => ({
          items: [makePost({ id: '1', title: 'Primero' })],
          total: deleted ? 10 : 11,
          limit: 10,
          offset: 0,
        }),
      } as Response;
    });
    vi.stubGlobal('fetch', fetchMock);

    renderPosts('/admin/posts');
    expect(await screen.findByText('Primero')).toBeInTheDocument();
    const page2Btn = await screen.findByRole('listitem', { name: '2' });
    await user.click(within(page2Btn).getByText('2'));
    expect(await screen.findByText('Último')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Borrar Último' }));
    await user.click(await screen.findByRole('button', { name: 'Borrar' }));

    expect(await screen.findByText('Primero')).toBeInTheDocument();
    const urls = fetchMock.mock.calls.map((c) => String(c[0]));
    // Tras borrar, la última GET pide offset=0 (página anterior), no offset=10.
    const lastGet = [...fetchMock.mock.calls].reverse().find((c) => !c[1]?.method);
    expect(String(lastGet![0])).toContain('offset=0');
    void urls;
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
