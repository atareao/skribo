import { describe, it, expect, vi, afterEach, beforeEach } from 'vitest';
import { act, render, screen, fireEvent, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter, RouterProvider } from 'react-router-dom';
import { Grid } from 'antd';
import { buildMediaMarkdown } from '../utils/markdown';

// Por defecto el editor se prueba en escritorio (sidebar visible).
beforeEach(() => {
  vi.spyOn(Grid, 'useBreakpoint').mockReturnValue({ md: true } as never);
});
import PostNew from './PostNew.tsx';
import PostEdit from './PostEdit.tsx';
import type { MediaFile, Post } from '../types/content';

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
  const router = createMemoryRouter(
    [
      { path: '/admin/posts', element: <div>Listado de posts</div> },
      { path: '/admin/posts/new', element: <PostNew /> },
      { path: '/admin/posts/:id', element: <PostEdit /> },
    ],
    { initialEntries: ['/admin/posts/new'] },
  );
  return render(<RouterProvider router={router} />);
}

function renderEdit(id = '123') {
  const router = createMemoryRouter(
    [
      { path: '/admin/posts', element: <div>Listado de posts</div> },
      { path: '/admin/posts/new', element: <PostNew /> },
      { path: '/admin/posts/:id', element: <PostEdit /> },
    ],
    { initialEntries: [`/admin/posts/${id}`] },
  );
  return render(<RouterProvider router={router} />);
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

    await user.type(screen.getByLabelText(/^título$/i), 'Mi post nuevo');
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
    expect(body.term_slugs).toEqual([]);
    expect(body).not.toHaveProperty('password_hash');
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

    await user.type(screen.getByLabelText(/^título$/i), 'Mi post');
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

    await user.type(screen.getByLabelText(/^título$/i), 'Mi post');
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

    fireEvent.click(screen.getByRole('tab', { name: 'Vista previa' }));
    expect(await screen.findByRole('heading', { name: 'Encabezado preview' })).toBeInTheDocument();
    // El HTML crudo se muestra como texto, no se ejecuta ni crea elementos script
    expect(container.querySelector('script')).toBeNull();
    expect(screen.getAllByText(/<script>alert\(1\)<\/script>/).length).toBeGreaterThan(0);
  });
});

const podcastPost: Post = {
  ...existingPost,
  id: 'p1',
  slug: 'episodio-1',
  post_type: 'podcast',
  podcast: {
    audio_url: 'https://example.com/ep1.mp3',
    audio_type: 'audio/mpeg',
    duration_seconds: 1800,
    episode_number: 7,
    season_number: 2,
    episode_type: 'full',
    explicit: true,
    guid: 'guid-123',
  },
  term_slugs: ['react', 'rust'],
};

const softwarePost: Post = {
  ...existingPost,
  id: 's1',
  slug: 'mi-app',
  post_type: 'software',
  software: {
    version: '1.2.3',
    license: 'MIT',
    repository_url: 'https://example.com/repo',
    download_url: 'https://example.com/app.tar.gz',
    changelog_md: '# Cambios',
    requirements_md: 'Linux',
    platform: 'linux',
    architecture: 'x86_64',
  },
  term_slugs: ['utilidad'],
};

describe('Editor de posts: metadatos 1:1 y términos', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('muestra la sección de podcast y pre-rellena metadatos y términos en edición', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => jsonResponse(200, podcastPost)),
    );

    renderEdit('p1');

    expect(await screen.findByText(/metadatos de podcast/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/URL de audio/i)).toHaveValue('https://example.com/ep1.mp3');
    expect(screen.getByLabelText(/tipo de audio/i)).toHaveValue('audio/mpeg');
    expect(screen.getByLabelText(/duración/i)).toHaveValue('1800');
    expect(screen.getByLabelText(/número de episodio/i)).toHaveValue('7');
    expect(screen.getByLabelText(/número de temporada/i)).toHaveValue('2');
    expect(screen.getByLabelText(/tipo de episodio/i)).toHaveValue('full');
    expect(screen.getByLabelText(/guid/i)).toHaveValue('guid-123');
    expect(screen.getByRole('switch', { name: /explícito/i })).toHaveAttribute(
      'aria-checked',
      'true',
    );
    expect(screen.getByLabelText(/términos/i)).toHaveValue('react, rust');
    expect(screen.queryByText(/metadatos de software/i)).not.toBeInTheDocument();
  });

  it('muestra la sección de software y pre-rellena metadatos y términos en edición', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => jsonResponse(200, softwarePost)),
    );

    renderEdit('s1');

    expect(await screen.findByText(/metadatos de software/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/versión/i)).toHaveValue('1.2.3');
    expect(screen.getByLabelText(/licencia/i)).toHaveValue('MIT');
    expect(screen.getByLabelText(/URL del repositorio/i)).toHaveValue('https://example.com/repo');
    expect(screen.getByLabelText(/URL de descarga/i)).toHaveValue(
      'https://example.com/app.tar.gz',
    );
    expect(screen.getByLabelText(/changelog/i)).toHaveValue('# Cambios');
    expect(screen.getByLabelText(/requisitos/i)).toHaveValue('Linux');
    expect(screen.getByLabelText(/plataforma/i)).toHaveValue('linux');
    expect(screen.getByLabelText(/arquitectura/i)).toHaveValue('x86_64');
    expect(screen.getByLabelText(/términos/i)).toHaveValue('utilidad');
    expect(screen.queryByText(/metadatos de podcast/i)).not.toBeInTheDocument();
  });

  it('no muestra secciones de metadatos para un post normal, pero sí Términos', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => jsonResponse(200, existingPost)),
    );

    renderEdit('123');

    expect(await screen.findByDisplayValue('Post existente')).toBeInTheDocument();
    expect(screen.queryByText(/metadatos de podcast/i)).not.toBeInTheDocument();
    expect(screen.queryByText(/metadatos de software/i)).not.toBeInTheDocument();
    expect(screen.getByLabelText(/términos/i)).toBeInTheDocument();
  });

  it('envía term_slugs (trim, sin vacíos ni duplicados) al crear un post, sin podcast ni software', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'POST') {
        return jsonResponse(201, existingPost);
      }
      return jsonResponse(200, existingPost);
    });
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/^título$/i), 'Post con términos');
    await user.type(screen.getByLabelText(/slug/i), 'post-con-terminos');
    await user.type(screen.getByLabelText(/términos/i), ' react, rust , react,, podcast ');
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const postCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'POST');
    const body = JSON.parse(postCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body.term_slugs).toEqual(['react', 'rust', 'podcast']);
    expect(body).not.toHaveProperty('podcast');
    expect(body).not.toHaveProperty('software');
  });

  it('sincroniza software y términos al editar (PUT), sin podcast', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'PUT') {
        return jsonResponse(200, softwarePost);
      }
      return jsonResponse(200, softwarePost);
    });
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('s1');

    const versionInput = await screen.findByLabelText(/versión/i);
    await user.clear(versionInput);
    await user.type(versionInput, '2.0.0');
    const termsInput = screen.getByLabelText(/términos/i);
    await user.clear(termsInput);
    await user.type(termsInput, 'utilidad{enter}cli');
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const putCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'PUT');
    expect(putCall?.[0]).toBe('/api/admin/posts/s1');
    const body = JSON.parse(putCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body.post_type).toBe('software');
    expect(body.software).toMatchObject({
      version: '2.0.0',
      license: 'MIT',
      repository_url: 'https://example.com/repo',
      platform: 'linux',
      architecture: 'x86_64',
    });
    expect(body).not.toHaveProperty('podcast');
    expect(body.term_slugs).toEqual(['utilidad', 'cli']);
  });

  it('sincroniza podcast y términos al editar (PUT)', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'PUT') {
        return jsonResponse(200, podcastPost);
      }
      return jsonResponse(200, podcastPost);
    });
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('p1');

    const termsInput = await screen.findByLabelText(/términos/i);
    await user.clear(termsInput);
    await user.type(termsInput, 'nuevo, react');
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const putCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'PUT');
    expect(putCall?.[0]).toBe('/api/admin/posts/p1');
    const body = JSON.parse(putCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body.podcast).toMatchObject({
      audio_url: 'https://example.com/ep1.mp3',
      duration_seconds: 1800,
      episode_number: 7,
      season_number: 2,
      explicit: true,
    });
    expect(body.term_slugs).toEqual(['nuevo', 'react']);
    expect(body).not.toHaveProperty('software');
  });

  it('bloquea el guardado de un podcast sin URL de audio', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'PUT') {
        return jsonResponse(200, podcastPost);
      }
      return jsonResponse(200, podcastPost);
    });
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('p1');

    const audioInput = await screen.findByLabelText(/URL de audio/i);
    await user.clear(audioInput);
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText(/URL de audio es obligatoria/i)).toBeInTheDocument();
    expect(fetchMock.mock.calls.some((call) => call[1]?.method === 'PUT')).toBe(false);
  });

  it('bloquea el guardado de un software sin versión', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'PUT') {
        return jsonResponse(200, softwarePost);
      }
      return jsonResponse(200, softwarePost);
    });
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('s1');

    const versionInput = await screen.findByLabelText(/versión/i);
    await user.clear(versionInput);
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText(/versión es obligatoria/i)).toBeInTheDocument();
    expect(fetchMock.mock.calls.some((call) => call[1]?.method === 'PUT')).toBe(false);
  });

  it('envía term_slugs como [] al editar cuando se borran todos los términos', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'PUT') {
        return jsonResponse(200, podcastPost);
      }
      return jsonResponse(200, podcastPost);
    });
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('p1');

    const termsInput = await screen.findByLabelText(/términos/i);
    await user.clear(termsInput);
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();
    const putCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'PUT');
    const body = JSON.parse(putCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body.term_slugs).toEqual([]);
  });
});

describe('Editor de posts: a11y, validación y contraseña retirada', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('no muestra campo de contraseña en edición y nunca envía password_hash', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'PUT') {
        return jsonResponse(200, existingPost);
      }
      return jsonResponse(200, existingPost);
    });
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('123');
    await screen.findByDisplayValue('Post existente');

    expect(screen.queryByLabelText(/contraseña/i)).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();
    const putCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'PUT');
    const body = JSON.parse(putCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body).not.toHaveProperty('password_hash');
  });

  it('marca errores de campo con aria-invalid/aria-describedby y enfoca el primero', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async () => jsonResponse(201, existingPost));
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.click(screen.getByRole('button', { name: /guardar/i }));

    const titleInput = await screen.findByLabelText(/^título$/i);
    const titleError = await screen.findByText('El título es obligatorio');
    expect(titleInput).toHaveAttribute('aria-invalid', 'true');
    expect(titleError).toHaveAttribute('id');
    expect(titleInput).toHaveAttribute('aria-describedby', titleError.getAttribute('id'));
    expect(document.activeElement).toBe(titleInput);
    // No se envía ningún POST/PUT (el GET de plantillas del montaje es esperado).
    const mutatingCalls = (fetchMock.mock.calls as unknown[][]).filter((call) =>
      ['POST', 'PUT'].includes(
        (((call[1] as RequestInit | undefined)?.method ?? 'GET') as string).toUpperCase(),
      ),
    );
    expect(mutatingCalls).toHaveLength(0);
  });

  it('la alerta 404 de carga ofrece acción para volver al listado', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async () => jsonResponse(404, { error: 'not found' }));
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('inexistente');

    expect(await screen.findByText(/post no encontrado/i)).toBeInTheDocument();
    const back = screen.getByRole('button', { name: /volver al listado/i });
    await user.click(back);
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();
  });

  it('bloquea guardado de capítulo sin tutorial_id con error de campo', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'POST') return jsonResponse(201, existingPost);
      return jsonResponse(200, existingPost);
    });
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/^título$/i), 'Capítulo suelto');
    await user.type(screen.getByLabelText(/slug/i), 'capitulo-suelto');

    // Cambiar tipo a chapter via el onChange expuesto por AntD Select (combobox)
    const typeInput = screen.getByLabelText(/tipo/i);
    fireEvent.mouseDown(typeInput);
    const option = await screen.findByTitle('chapter');
    fireEvent.click(option);

    await user.click(screen.getByRole('button', { name: /guardar/i }));

    const err = await screen.findByText(/tutorial.*obligatorio/i);
    expect(err).toBeInTheDocument();
    const tutorialInput = screen.getByLabelText(/tutorial id/i);
    expect(tutorialInput).toHaveAttribute('aria-invalid', 'true');
    expect(fetchMock.mock.calls.some((call) => call[1]?.method === 'POST')).toBe(false);
  });

  it('bloquea guardado con visibilidad password y muestra aviso (sin enviar password_hash)', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'POST') return jsonResponse(201, existingPost);
      return jsonResponse(200, existingPost);
    });
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/^título$/i), 'Secreto');
    await user.type(screen.getByLabelText(/slug/i), 'secreto');

    const visInput = screen.getByLabelText(/visibilidad/i);
    fireEvent.mouseDown(visInput);
    const option = await screen.findByTitle('password');
    fireEvent.click(option);

    // Debe mostrar aviso de que la gestión de contraseña llegará después
    expect(await screen.findByText(/contrase.*fase posterior|contrase.*no disponible|gestión de contraseña/i)).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /guardar/i }));

    // Debe bloquearse con aviso claro (no enviar)
    expect(await screen.findByText(/no se puede guardar|contrase.*no disponible|elige otra visibilidad/i)).toBeInTheDocument();
    expect(fetchMock.mock.calls.some((call) => call[1]?.method === 'POST')).toBe(false);
  });

  it('cambia de tipo post->podcast y post->software y refleja secciones', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => jsonResponse(200, existingPost)));

    renderEdit('123');
    await screen.findByDisplayValue('Post existente');

    // post -> podcast
    const typeInput = screen.getByLabelText(/tipo/i);
    fireEvent.mouseDown(typeInput);
    fireEvent.click(await screen.findByTitle('podcast'));
    expect(await screen.findByText(/metadatos de podcast/i)).toBeInTheDocument();
    expect(screen.queryByText(/metadatos de software/i)).not.toBeInTheDocument();

    // podcast -> software
    fireEvent.mouseDown(screen.getByLabelText(/^tipo$/i));
    fireEvent.click(await screen.findByTitle('software'));
    expect(await screen.findByText(/metadatos de software/i)).toBeInTheDocument();
    expect(screen.queryByText(/metadatos de podcast/i)).not.toBeInTheDocument();
  });
});


describe('Editor de posts: medios (insertar imagen e imagen destacada)', () => {
  const mediaItem: MediaFile = {
    id: 'm1',
    filename: '2026/12/foto.png',
    original_name: 'foto.png',
    mime_type: 'image/png',
    size_bytes: 2048,
    width: 800,
    height: 600,
    alt_text: 'Alt previo',
    caption: null,
    post_id: null,
    sha256: 'deadbeef',
    variants: [
      { width: 320, height: 240, path: '2026/12/foto-320.webp', url: '/media/2026/12/foto-320.webp', size_bytes: 1000 },
    ],
    url: '/media/2026/12/foto.png',
    created_at: '2026-12-12T10:00:00Z',
    updated_at: '2026-12-12T10:00:00Z',
  };

  const mediaList = { items: [mediaItem], total: 1, limit: 8, offset: 0 };

  function makeFetchMock(postResponse: Post = existingPost) {
    return vi.fn(async (input: RequestInfo, init?: RequestInit) => {
      const url = String(input);
      if (url.startsWith('/api/admin/media')) return jsonResponse(200, mediaList);
      if (init?.method === 'POST') return jsonResponse(201, postResponse);
      if (init?.method === 'PUT') return jsonResponse(200, postResponse);
      return jsonResponse(200, postResponse);
    });
  }

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('inserta una imagen en la posición del cursor desde el selector de medios', { timeout: 15000 }, async () => {
    const user = userEvent.setup();
    const fetchMock = makeFetchMock();
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/^título$/i), 'Post con imagen');
    await user.type(screen.getByLabelText(/slug/i), 'post-con-imagen');

    const content = screen.getByLabelText(/contenido/i) as HTMLTextAreaElement;
    await user.type(content, 'Hola mundo');
    content.setSelectionRange(4, 4);

    await user.click(screen.getByRole('button', { name: /^imagen$/i }));
    expect(await screen.findByText('foto.png')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: /seleccionar foto\.png/i }));

    await waitFor(() => {
      expect(content).toHaveValue('Hola![Alt previo](/media/2026/12/foto.png) mundo');
    });
  });

  it('elige la imagen destacada y envía featured_media_id al guardar', async () => {
    const user = userEvent.setup();
    const fetchMock = makeFetchMock();
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/^título$/i), 'Post destacado');
    await user.type(screen.getByLabelText(/slug/i), 'post-destacado');

    await user.click(screen.getByRole('button', { name: /seleccionar imagen destacada/i }));
    await user.click(await screen.findByRole('button', { name: /seleccionar foto\.png/i }));

    expect(
      await screen.findByRole('img', { name: /^imagen destacada seleccionada$/i }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const postCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'POST');
    expect(postCall).toBeDefined();
    const body = JSON.parse(postCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body.featured_media_id).toBe('m1');
  }, 20000);

  it('carga la imagen destacada existente y la conserva al guardar', async () => {
    const user = userEvent.setup();
    const postWithFeatured: Post = {
      ...existingPost,
      featured_media_id: 'm9',
      featured_image_url: '/media/2026/12/destacada.png',
    };
    const fetchMock = makeFetchMock(postWithFeatured);
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('123');

    const preview = await screen.findByRole('img', { name: /^imagen destacada seleccionada$/i });
    expect(preview).toHaveAttribute('src', '/media/2026/12/destacada.png');

    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const putCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'PUT');
    expect(putCall).toBeDefined();
    const body = JSON.parse(putCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body.featured_media_id).toBe('m9');
  });

  it('permite quitar la imagen destacada y envía featured_media_id nulo', async () => {
    const user = userEvent.setup();
    const fetchMock = makeFetchMock();
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/^título$/i), 'Post sin destacada');
    await user.type(screen.getByLabelText(/slug/i), 'post-sin-destacada');

    await user.click(screen.getByRole('button', { name: /seleccionar imagen destacada/i }));
    await user.click(await screen.findByRole('button', { name: /seleccionar foto\.png/i }));
    expect(
      await screen.findByRole('img', { name: /^imagen destacada seleccionada$/i }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /quitar imagen destacada/i }));
    expect(screen.queryByRole('img', { name: /^imagen destacada seleccionada$/i })).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const postCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'POST');
    const body = JSON.parse(postCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body).toHaveProperty('featured_media_id', null);
  }, 20000);
});

describe('Editor de posts: UX auditoría post-editor-ux', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    localStorage.clear();
  });

  it('en modo Previa la toolbar no está disponible y no altera el contenido', async () => {
    const user = userEvent.setup();
    vi.stubGlobal('fetch', vi.fn(async () => jsonResponse(201, existingPost)));

    renderNew();

    const content = screen.getByLabelText(/contenido/i) as HTMLTextAreaElement;
    await user.type(content, 'Hola mundo');
    expect(content).toHaveValue('Hola mundo');

    fireEvent.click(screen.getByRole('tab', { name: 'Vista previa' }));

    expect(
      screen.queryByRole('toolbar', { name: /barra de herramientas markdown/i }),
    ).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^imagen$/i })).not.toBeInTheDocument();

    // El contenido sigue intacto al volver a editar
    fireEvent.click(screen.getByRole('tab', { name: 'Editar' }));
    expect(screen.getByLabelText(/contenido/i)).toHaveValue('Hola mundo');
  });

  it('con banner de borrador visible, seguir editando autoguarda y Recuperar restaura el borrador capturado', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    try {
      const draftKey = 'skribo-post-draft:new';
      const capturedDraft = {
        slug: 'borrador-capturado',
        postType: 'post',
        title: 'Título capturado',
        summary: '',
        contentMd: 'Contenido capturado',
        postStatus: 'draft',
        visibility: 'public',
        tutorialId: '',
        chapterOrder: 0,
        featuredMediaId: null,
        featuredImageUrl: null,
        termInput: '',
        podcastAudioUrl: '',
        podcastAudioType: 'audio/mpeg',
        podcastDurationSeconds: undefined,
        podcastEpisodeNumber: undefined,
        podcastSeasonNumber: undefined,
        podcastEpisodeType: '',
        podcastExplicit: false,
        podcastGuid: '',
        softwareVersion: '',
        softwareLicense: '',
        softwareRepositoryUrl: '',
        softwareDownloadUrl: '',
        softwareChangelogMd: '',
        softwareRequirementsMd: '',
        softwarePlatform: '',
        softwareArchitecture: '',
      };
      localStorage.setItem(draftKey, JSON.stringify(capturedDraft));
      vi.stubGlobal('fetch', vi.fn(async () => jsonResponse(201, existingPost)));

      const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
      renderNew();

      expect(
        await screen.findByText(/hay un borrador local sin guardar/i),
      ).toBeInTheDocument();

      const titleInput = screen.getByLabelText(/^título$/i);
      await user.clear(titleInput);
      await user.type(titleInput, 'Nuevo título en curso');

      await act(async () => {
        await vi.advanceTimersByTimeAsync(1000);
      });

      const savedRaw = localStorage.getItem(draftKey);
      expect(savedRaw).not.toBeNull();
      const saved = JSON.parse(savedRaw as string) as { title: string };
      expect(saved.title).toBe('Nuevo título en curso');

      await user.click(screen.getByRole('button', { name: /recuperar borrador/i }));
      expect(screen.getByLabelText(/^título$/i)).toHaveValue('Título capturado');
      expect(screen.getByLabelText(/slug/i)).toHaveValue('borrador-capturado');
      expect(screen.getByLabelText(/contenido/i)).toHaveValue('Contenido capturado');
    } finally {
      vi.useRealTimers();
      localStorage.clear();
    }
  });
});

describe('Editor de posts: sección SEO', () => {
  const seoMediaItem: MediaFile = {
    id: 'm-og',
    filename: '2026/12/og.png',
    original_name: 'og.png',
    mime_type: 'image/png',
    size_bytes: 2048,
    width: 1200,
    height: 630,
    alt_text: 'Imagen para compartir',
    caption: null,
    post_id: null,
    sha256: 'beef',
    variants: [
      { width: 320, height: 168, path: '2026/12/og-320.webp', url: '/media/2026/12/og-320.webp', size_bytes: 1000 },
    ],
    url: '/media/2026/12/og.png',
    created_at: '2026-12-12T10:00:00Z',
    updated_at: '2026-12-12T10:00:00Z',
  };

  const seoPost: Post = {
    ...existingPost,
    id: 'seo1',
    meta_title: 'Meta título previo',
    meta_description: 'Meta descripción previa',
    canonical_url: 'https://example.com/canonica',
    og_title: 'Título OG previo',
    og_description: 'Descripción OG previa',
    og_image_id: 'm-og',
    robots_noindex: 1,
    focus_keyword: 'palabra previa',
  };

  function makeSeoFetchMock(postResponse: Post = seoPost) {
    return vi.fn(async (input: RequestInfo, init?: RequestInit) => {
      const url = String(input);
      if (url.startsWith('/api/admin/media')) {
        return jsonResponse(200, { items: [seoMediaItem], total: 1, limit: 8, offset: 0 });
      }
      if (init?.method === 'POST') return jsonResponse(201, postResponse);
      if (init?.method === 'PUT') return jsonResponse(200, postResponse);
      return jsonResponse(200, postResponse);
    });
  }

  afterEach(() => {
    vi.unstubAllGlobals();
    localStorage.clear();
  });

  it('renderiza la sección SEO con todos los campos, contadores y el switch sin marcar', async () => {
    vi.stubGlobal('fetch', makeSeoFetchMock(existingPost));

    renderNew();

    await screen.findByLabelText(/^título$/i);
    fireEvent.click(screen.getByRole('tab', { name: 'SEO' }));
    expect(await screen.findByRole('heading', { name: /seo/i })).toBeInTheDocument();
    expect(screen.getByLabelText(/meta título/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/meta descripción/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/url canónica/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/título opengraph/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/descripción opengraph/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/palabra clave objetivo/i)).toBeInTheDocument();
    expect(screen.getByRole('switch', { name: /no indexar/i })).not.toBeChecked();
    expect(screen.getByRole('button', { name: /seleccionar imagen opengraph/i })).toBeInTheDocument();
    // Contadores-guía visibles desde el inicio (0/60 y 0/160).
    expect(screen.getByText(/0\/60/)).toBeInTheDocument();
    expect(screen.getByText(/0\/160/)).toBeInTheDocument();
  });

  it('actualiza el contador al escribir el meta título', async () => {
    const user = userEvent.setup();
    vi.stubGlobal('fetch', makeSeoFetchMock(existingPost));

    renderNew();

    await screen.findByLabelText(/^título$/i);
    fireEvent.click(screen.getByRole('tab', { name: 'SEO' }));
    await user.type(await screen.findByLabelText(/meta título/i), 'Hola SEO');
    expect(await screen.findByText(/8\/60/)).toBeInTheDocument();
  });

  it('envía todos los campos SEO (con robots_noindex como 0/1) al crear', async () => {
    const user = userEvent.setup();
    const fetchMock = makeSeoFetchMock(existingPost);
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/^título$/i), 'Post SEO');
    await user.type(screen.getByLabelText(/slug/i), 'post-seo');
    fireEvent.click(screen.getByRole('tab', { name: 'SEO' }));
    await user.type(await screen.findByLabelText(/meta título/i), 'Meta título SEO');
    await user.type(await screen.findByLabelText(/meta descripción/i), 'Descripción SEO del post');
    await user.type(await screen.findByLabelText(/url canónica/i), 'https://example.com/post-seo');
    await user.type(await screen.findByLabelText(/título opengraph/i), 'Título para compartir');
    await user.type(await screen.findByLabelText(/descripción opengraph/i), 'Resumen para compartir');
    await user.type(await screen.findByLabelText(/palabra clave objetivo/i), 'react rust');

    await user.click(screen.getByRole('button', { name: /seleccionar imagen opengraph/i }));
    await user.click(await screen.findByRole('button', { name: /seleccionar og\.png/i }));
    expect(
      await screen.findByRole('img', { name: /imagen opengraph seleccionada/i }),
    ).toBeInTheDocument();

    await user.click(screen.getByRole('switch', { name: /no indexar/i }));

    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const postCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'POST');
    const body = JSON.parse(postCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body).toMatchObject({
      meta_title: 'Meta título SEO',
      meta_description: 'Descripción SEO del post',
      canonical_url: 'https://example.com/post-seo',
      og_title: 'Título para compartir',
      og_description: 'Resumen para compartir',
      og_image_id: 'm-og',
      robots_noindex: 1,
      focus_keyword: 'react rust',
    });
  }, 20000);

  it('precarga los campos SEO al editar y los conserva en el PUT', async () => {
    const user = userEvent.setup();
    const fetchMock = makeSeoFetchMock(seoPost);
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('seo1');

    await screen.findByDisplayValue('Post existente');
    fireEvent.click(screen.getByRole('tab', { name: 'SEO' }));
    expect(await screen.findByLabelText(/meta título/i)).toHaveValue('Meta título previo');
    expect(screen.getByLabelText(/meta descripción/i)).toHaveValue('Meta descripción previa');
    expect(screen.getByLabelText(/url canónica/i)).toHaveValue('https://example.com/canonica');
    expect(screen.getByLabelText(/título opengraph/i)).toHaveValue('Título OG previo');
    expect(screen.getByLabelText(/descripción opengraph/i)).toHaveValue('Descripción OG previa');
    expect(screen.getByLabelText(/palabra clave objetivo/i)).toHaveValue('palabra previa');
    expect(screen.getByRole('switch', { name: /no indexar/i })).toBeChecked();

    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const putCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'PUT');
    const body = JSON.parse(putCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body).toMatchObject({
      meta_title: 'Meta título previo',
      meta_description: 'Meta descripción previa',
      canonical_url: 'https://example.com/canonica',
      og_title: 'Título OG previo',
      og_description: 'Descripción OG previa',
      og_image_id: 'm-og',
      robots_noindex: 1,
      focus_keyword: 'palabra previa',
    });
  });

  it('sin imagen OpenGraph propia, la vista previa cae a la imagen destacada', async () => {
    const postWithFeatured: Post = {
      ...existingPost,
      featured_media_id: 'm9',
      featured_image_url: '/media/2026/12/destacada.png',
    };
    vi.stubGlobal('fetch', makeSeoFetchMock(postWithFeatured));

    renderEdit('123');

    await screen.findByDisplayValue('Post existente');
    fireEvent.click(screen.getByRole('tab', { name: 'SEO' }));
    // La previsualización OG reutiliza la imagen destacada como fallback.
    // Verificamos que la imagen mostrada en la sección SEO tenga la misma URL que la destacada.
    const seoPreview = await screen.findByRole('img', { name: /imagen destacada \(fallback opengraph\)/i });
    expect(seoPreview).toHaveAttribute('src', '/media/2026/12/destacada.png');
    expect(screen.getByText(/se usará la imagen destacada/i)).toBeInTheDocument();
  });
});

describe('buildMediaMarkdown (F1: inserción Markdown saneada)', () => {
  it('sanea un alt/nombre problemático con corchetes y paréntesis', () => {
    const md = buildMediaMarkdown('foto (1) [ver].png', '/media/2026/12/foto (1).png');
    expect(md).toBe('![foto (1) ver.png](/media/2026/12/foto%20%281%29.png)');
  });

  it('colapsa saltos de línea a espacios en el alt', () => {
    const md = buildMediaMarkdown('línea uno\nlínea dos\r\ntres', '/media/x.png');
    expect(md).toBe('![línea uno línea dos tres](/media/x.png)');
  });

  it('limita la longitud del alt a 200 caracteres', () => {
    const md = buildMediaMarkdown('a'.repeat(300), '/media/x.png');
    const alt = md.slice(2, md.indexOf(']'));
    expect(alt.length).toBeLessThanOrEqual(200);
    expect(md).toContain('](/media/x.png)');
  });

  it('codifica los paréntesis de la URL para no romper la etiqueta', () => {
    expect(buildMediaMarkdown('alt', '/media/a(1).png')).toBe('![alt](/media/a%281%29.png)');
  });
});

describe('Editor de posts: plantilla (template_name)', () => {
  // Mezcla seleccionables (subconjunto de detalle) y no seleccionables para
  // comprobar el filtrado.
  const templatesList = [
    { name: 'base.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: false },
    { name: 'chapter.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: true },
    { name: 'detail.html', modified: true, version: 2, updated_at: '2026-01-01T00:00:00Z', is_default: true, is_custom: false, selectable: true },
    { name: 'home.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: false },
    { name: 'podcast.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: true },
    { name: 'software.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: true },
    { name: 'tutorial.html', modified: false, version: null, updated_at: null, is_default: true, is_custom: false, selectable: true },
  ];

  function makeTemplateFetchMock(post: Post = existingPost) {
    return vi.fn(async (input: RequestInfo, init?: RequestInit) => {
      const url = String(input);
      const method = (init?.method ?? 'GET').toUpperCase();
      if (
        (url === '/api/admin/templates' || url.startsWith('/api/admin/templates?')) &&
        method === 'GET'
      ) {
        // Espejo del backend: sin limit (o <= 0) el limit efectivo es 20.
        const query = new URLSearchParams(url.split('?')[1] ?? '');
        const parsedLimit = query.get('limit') !== null ? Number(query.get('limit')) : null;
        const limit =
          parsedLimit !== null && Number.isFinite(parsedLimit) && parsedLimit > 0
            ? parsedLimit
            : 20;
        const parsedOffset = query.get('offset') !== null ? Number(query.get('offset')) : null;
        const offset =
          parsedOffset !== null && Number.isFinite(parsedOffset)
            ? Math.max(0, parsedOffset)
            : 0;
        return jsonResponse(200, {
          items: templatesList.slice(offset, offset + limit),
          total: templatesList.length,
          limit,
          offset,
        });
      }
      if (url === `/api/admin/posts/${post.id}` && method === 'GET') {
        return jsonResponse(200, post);
      }
      if (url === '/api/admin/posts' && method === 'POST') {
        return jsonResponse(201, post);
      }
      if (url.startsWith('/api/admin/posts/') && method === 'PUT') {
        return jsonResponse(200, post);
      }
      return jsonResponse(200, post);
    });
  }

  async function chooseTemplateOption(label: string) {
    const tab = screen.getByRole('tab', { name: 'Plantilla' });
    if (tab.getAttribute('aria-selected') !== 'true') {
      fireEvent.click(tab);
    }
    await waitFor(() => {
      expect(screen.getByRole('tabpanel', { name: 'Plantilla' })).toBeInTheDocument();
    });
    const select = await screen.findByRole('combobox', { name: /^plantilla$/i });
    fireEvent.mouseDown(select);
    fireEvent.click(await screen.findByTitle(label));
  }

  it('carga solo las plantillas de detalle seleccionables y muestra «Automática (por defecto)»', async () => {
    const fetchMock = makeTemplateFetchMock();
    vi.stubGlobal('fetch', fetchMock);
    renderNew();

    // El backend sin limit devuelve máx. 20: el selector pide un límite
    // amplio explícito para no quedar truncado.
    await waitFor(() => {
      expect(
        fetchMock.mock.calls.some(
          ([input]) => String(input) === '/api/admin/templates?limit=200',
        ),
      ).toBe(true);
    });

    fireEvent.click(screen.getByRole('tab', { name: 'Plantilla' }));
    const select = await screen.findByRole('combobox', { name: /^plantilla$/i });
    expect(select).toBeInTheDocument();

    // Abre el selector y comprueba las opciones
    fireEvent.mouseDown(select);
    // AntD marca con title tanto el valor seleccionado como la opción del
    // desplegable: por eso findAllByTitle (puede haber ambos).
    expect((await screen.findAllByTitle('Automática (por defecto)')).length).toBeGreaterThan(0);
    // Seleccionables (subconjunto)
    expect(await screen.findByTitle('detail.html (modificada)')).toBeInTheDocument();
    expect(await screen.findByTitle('podcast.html')).toBeInTheDocument();
    expect(await screen.findByTitle('software.html')).toBeInTheDocument();
    expect(await screen.findByTitle('tutorial.html')).toBeInTheDocument();
    expect(await screen.findByTitle('chapter.html')).toBeInTheDocument();
    // No seleccionables: se filtran
    expect(screen.queryByTitle('base.html')).not.toBeInTheDocument();
    expect(screen.queryByTitle('home.html')).not.toBeInTheDocument();
  });

  it('al elegir una plantilla concreta el payload incluye template_name', async () => {
    const user = userEvent.setup();
    const fetchMock = makeTemplateFetchMock();
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/^título$/i), 'Post con plantilla');
    await user.type(screen.getByLabelText(/slug/i), 'post-con-plantilla');

    await chooseTemplateOption('detail.html (modificada)');

    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const postCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'POST');
    const body = JSON.parse(postCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body.template_name).toBe('detail.html');
  });

  it('con «Automática» seleccionada el payload envía template_name null', async () => {
    const user = userEvent.setup();
    const postWithTemplate: Post = { ...existingPost, template_name: 'detail.html' };
    const fetchMock = makeTemplateFetchMock(postWithTemplate);
    vi.stubGlobal('fetch', fetchMock);

    renderEdit('123');
    await screen.findByDisplayValue('Post existente');

    // El selector precarga la plantilla del post; se cambia a Automática
    fireEvent.click(screen.getByRole('tab', { name: 'Plantilla' }));
    await chooseTemplateOption('Automática (por defecto)');

    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const putCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'PUT');
    const body = JSON.parse(putCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body.template_name).toBeNull();
  });

  it('restaura la selección de plantilla desde el borrador local', async () => {
    const user = userEvent.setup();
    localStorage.setItem(
      'skribo-post-draft:new',
      JSON.stringify({
        title: 'Borrador con plantilla',
        slug: 'borrador-plantilla',
        contentMd: 'x',
        templateName: 'home.html',
      }),
    );
    vi.stubGlobal('fetch', makeTemplateFetchMock());
    renderNew();

    await user.click(await screen.findByRole('button', { name: /recuperar borrador/i }));

    // Al guardar viaja template_name de la plantilla restaurada del borrador.
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const fetchMock = globalThis.fetch as unknown as ReturnType<typeof vi.fn>;
    const postCall = fetchMock.mock.calls.find(
      (call) => (call[1] as RequestInit | undefined)?.method === 'POST',
    );
    const body = JSON.parse((postCall?.[1] as RequestInit).body as string) as Record<string, unknown>;
    expect(body.template_name).toBe('home.html');
  });

  it('al cambiar a un tipo no soportado limpia template_name y el payload lo envía null', async () => {
    const user = userEvent.setup();
    const fetchMock = makeTemplateFetchMock();
    vi.stubGlobal('fetch', fetchMock);

    renderNew();

    await user.type(screen.getByLabelText(/^título$/i), 'Post con plantilla');
    await user.type(screen.getByLabelText(/slug/i), 'post-con-plantilla');

    // Se elige una plantilla en un tipo soportado (post)
    fireEvent.click(screen.getByRole('tab', { name: 'Plantilla' }));
    await chooseTemplateOption('detail.html (modificada)');

    // Cambia a un tipo fuera de TEMPLATE_POST_TYPES: el selector se oculta
    // y la selección debe limpiarse (no debe viajar invisible).
    fireEvent.mouseDown(screen.getByLabelText(/^tipo$/i));
    fireEvent.click(await screen.findByTitle('podcast'));
    expect(screen.queryByLabelText(/^plantilla$/i)).not.toBeInTheDocument();

    // Rellena el audio obligatorio del podcast y guarda
    await user.type(screen.getByLabelText(/url de audio/i), 'https://example.com/ep.mp3');
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();

    const postCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'POST');
    const body = JSON.parse(postCall?.[1]?.body as string) as Record<string, unknown>;
    expect(body.post_type).toBe('podcast');
    expect(body.template_name).toBeNull();
  }, 15000);
});
