import { describe, it, expect, vi, afterEach } from 'vitest';
import { render, screen, fireEvent } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import PostNew from './PostNew.tsx';
import PostEdit from './PostEdit.tsx';
import type { Post } from '../types/content';

function jsonResponse(status: number, body: unknown) {
  return {
    ok: status >= 200 && status < 300,
    status,
    json: async () => body,
    text: async () => JSON.stringify(body),
  } as Response;
}

const existingPost: Post = {
  id: '123',
  slug: 'post-existente',
  post_type: 'post',
  title: 'Post existente',
  summary: 'Resumen existente',
  content_md: '# Hola',
  content_html: '<h1>Hola</h1>',
  status: 'draft',
  visibility: 'public',
  password_hash: null,
  published_at: null,
  created_at: '2024-01-01',
  updated_at: '2024-01-01',
  tutorial_id: null,
  chapter_order: 0,
};

function renderNew() {
  return render(
    <MemoryRouter initialEntries={['/admin/posts/new']}>
      <Routes>
        <Route path="/admin/posts" element={<div>Listado de posts</div>} />
        <Route path="/admin/posts/new" element={<PostNew />} />
        <Route path="/admin/posts/:id" element={<PostEdit />} />
      </Routes>
    </MemoryRouter>,
  );
}

function renderEdit(id = '123') {
  return render(
    <MemoryRouter initialEntries={[`/admin/posts/${id}`]}>
      <Routes>
        <Route path="/admin/posts" element={<div>Listado de posts</div>} />
        <Route path="/admin/posts/new" element={<PostNew />} />
        <Route path="/admin/posts/:id" element={<PostEdit />} />
      </Routes>
    </MemoryRouter>,
  );
}

describe('Editor de posts', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('carga el post en modo edición (GET por id)', async () => {
    const fetchMock = vi.fn(async () => jsonResponse(200, existingPost));
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('123');

    expect(await screen.findByDisplayValue('Post existente')).toBeInTheDocument();
    expect(screen.getByLabelText(/slug/i)).toHaveValue('post-existente');
    expect(fetchMock).toHaveBeenCalledWith(
      '/api/admin/posts/123',
      expect.objectContaining({ credentials: 'include' }),
    );
  });

  it('envía POST al crear un post', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (input: RequestInfo, init?: RequestInit) => {
      void input;
      void init;
      return jsonResponse(201, {
        ...existingPost,
        id: '999',
        title: 'Mi post nuevo',
        slug: 'mi-post-nuevo',
      });
    });
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/t.tulo/i), 'Mi post nuevo');
    await user.type(screen.getByLabelText(/slug/i), 'mi-post-nuevo');
    await user.type(screen.getByLabelText(/contenido/i), '# Hola mundo');
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const postCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'POST');
    expect(postCall).toBeDefined();
    expect(postCall?.[0]).toBe('/api/admin/posts');
    const body = JSON.parse(postCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body).toMatchObject({
      slug: 'mi-post-nuevo',
      title: 'Mi post nuevo',
      post_type: 'post',
      content_md: '# Hola mundo',
      status: 'draft',
      visibility: 'public',
      chapter_order: 0,
    });
    expect(body).not.toHaveProperty('content_html');
    expect(body).not.toHaveProperty('podcast');
    expect(body).not.toHaveProperty('software');
    expect(body).not.toHaveProperty('term_slugs');
  });

  it('envía PUT al editar un post', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'PUT') {
        return jsonResponse(200, { ...existingPost, title: 'Título actualizado' });
      }
      return jsonResponse(200, existingPost);
    });
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('123');

    const titleInput = await screen.findByDisplayValue('Post existente');
    await user.clear(titleInput);
    await user.type(titleInput, 'Título actualizado');
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const putCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'PUT');
    expect(putCall).toBeDefined();
    expect(putCall?.[0]).toBe('/api/admin/posts/123');
    const body = JSON.parse(putCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body).toMatchObject({ title: 'Título actualizado', slug: 'post-existente' });
  });

  it('muestra error de campo en slug ante 409', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async () => jsonResponse(409, { error: 'slug duplicado' }));
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/t.tulo/i), 'Mi post');
    await user.type(screen.getByLabelText(/slug/i), 'slug-ocupado');
    await user.type(screen.getByLabelText(/contenido/i), 'Texto');
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText(/slug duplicado/i)).toBeInTheDocument();
    expect(screen.queryByText('Listado de posts')).not.toBeInTheDocument();
  });

  it('muestra alerta con el mensaje ante 400', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async () =>
      jsonResponse(400, { error: 'Contenido inválido según validación' }),
    );
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/t.tulo/i), 'Mi post');
    await user.type(screen.getByLabelText(/slug/i), 'mi-slug');
    await user.type(screen.getByLabelText(/contenido/i), 'Texto');
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText(/Contenido inválido según validación/i)).toBeInTheDocument();
    expect(screen.queryByText('Listado de posts')).not.toBeInTheDocument();
  });

  it('muestra "post no encontrado" ante 404 al cargar', async () => {
    const fetchMock = vi.fn(async () => jsonResponse(404, { error: 'not found' }));
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('inexistente');

    expect(await screen.findByText(/post no encontrado/i)).toBeInTheDocument();
  });

  it('previsualiza el Markdown de forma segura (sin HTML crudo)', async () => {
    const fetchMock = vi.fn(async () => jsonResponse(201, existingPost));
    vi.stubGlobal('fetch', fetchMock);

    const { container } = renderNew();

    fireEvent.change(screen.getByLabelText(/contenido/i), {
      target: { value: '# Encabezado preview\n\n<script>alert(1)</script>' },
    });

    expect(await screen.findByRole('heading', { name: 'Encabezado preview' })).toBeInTheDocument();
    // El HTML crudo se muestra como texto, no se ejecuta ni crea elementos script
    expect(container.querySelector('script')).toBeNull();
    expect(screen.getAllByText(/<script>alert\(1\)<\/script>/).length).toBeGreaterThan(0);
  });
});
