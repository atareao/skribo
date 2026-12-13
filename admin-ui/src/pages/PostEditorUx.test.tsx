import { describe, it, expect, vi, afterEach } from 'vitest';
import { screen, fireEvent, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Link, createMemoryRouter, RouterProvider } from 'react-router-dom';
import { Grid } from 'antd';
import { renderWithProviders } from '../test/renderWithProviders.tsx';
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

function mockBreakpoint(md: boolean) {
  vi.spyOn(Grid, 'useBreakpoint').mockReturnValue({ md } as never);
}

function renderNew() {
  const router = createMemoryRouter(
    [
      { path: '/admin/posts', element: <div>Listado de posts</div> },
      { path: '/admin/posts/new', element: <PostNew /> },
      { path: '/admin/posts/:id', element: <PostEdit /> },
    ],
    { initialEntries: ['/admin/posts/new'] },
  );
  return renderWithProviders(<RouterProvider router={router} />);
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
  return renderWithProviders(<RouterProvider router={router} />);
}

describe('PostEditor UX: layout dos columnas', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    localStorage.clear();
  });

  it('en escritorio muestra sidebar de ajustes sin pestañas', async () => {
    mockBreakpoint(true);
    renderNew();

    expect(screen.getByLabelText(/slug/i)).toBeInTheDocument();
    expect(screen.getByText('Ajustes')).toBeInTheDocument();
    expect(screen.getByLabelText(/^título$/i)).toBeInTheDocument();
    expect(screen.queryByRole('tab', { name: /ajustes/i })).not.toBeInTheDocument();
  });

  it('en móvil muestra pestañas Escribir/Ajustes y el slug solo aparece al activar Ajustes', async () => {
    const user = userEvent.setup();
    mockBreakpoint(false);
    renderNew();

    expect(screen.getByRole('tab', { name: /escribir/i })).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: /ajustes/i })).toBeInTheDocument();
    expect(screen.getByLabelText(/contenido/i)).toBeInTheDocument();
    expect(screen.queryByLabelText(/slug/i)).not.toBeInTheDocument();

    await user.click(screen.getByRole('tab', { name: /ajustes/i }));

    expect(screen.getByLabelText(/slug/i)).toBeInTheDocument();
  });
});

describe('PostEditor UX: toolbar, atajos y vistas', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    localStorage.clear();
  });

  it('aplica negrita desde la toolbar sobre la selección', async () => {
    const user = userEvent.setup();
    mockBreakpoint(true);
    renderNew();

    const content = screen.getByLabelText(/contenido/i) as HTMLTextAreaElement;
    fireEvent.change(content, { target: { value: 'Hola mundo' } });
    content.focus();
    content.setSelectionRange(5, 10);

    await user.click(screen.getByRole('button', { name: 'Negrita' }));

    expect(content).toHaveValue('Hola **mundo**');
  });

  it('aplica los atajos Ctrl/Cmd+B, Ctrl/Cmd+I y Ctrl/Cmd+K', () => {
    mockBreakpoint(true);
    renderNew();

    const content = screen.getByLabelText(/contenido/i) as HTMLTextAreaElement;

    fireEvent.change(content, { target: { value: 'Hola mundo' } });
    content.focus();
    content.setSelectionRange(5, 10);
    fireEvent.keyDown(content, { key: 'b', ctrlKey: true });
    expect(content).toHaveValue('Hola **mundo**');

    fireEvent.change(content, { target: { value: 'Hola mundo' } });
    content.setSelectionRange(5, 10);
    fireEvent.keyDown(content, { key: 'i', metaKey: true });
    expect(content).toHaveValue('Hola *mundo*');

    fireEvent.change(content, { target: { value: 'Hola mundo' } });
    content.setSelectionRange(5, 10);
    fireEvent.keyDown(content, { key: 'k', ctrlKey: true });
    expect(content).toHaveValue('Hola [mundo](url)');
  });

  it('alterna entre Editar, Previa y Dividido', async () => {
    const user = userEvent.setup();
    mockBreakpoint(true);
    renderNew();

    const content = screen.getByLabelText(/contenido/i) as HTMLTextAreaElement;
    fireEvent.change(content, { target: { value: '# Título vista' } });

    // Dividido por defecto: editor + previa a la vez.
    expect(await screen.findByRole('heading', { name: 'Título vista' })).toBeInTheDocument();
    expect(screen.getByLabelText(/contenido/i)).toBeInTheDocument();

    await user.click(screen.getByText('Previa'));
    await waitFor(() => {
      expect(screen.queryByLabelText(/contenido/i)).not.toBeInTheDocument();
    });
    expect(screen.getByRole('heading', { name: 'Título vista' })).toBeInTheDocument();

    await user.click(screen.getByText('Editar'));
    await waitFor(() => {
      expect(screen.getByLabelText(/contenido/i)).toBeInTheDocument();
    });
    expect(screen.queryByRole('heading', { name: 'Título vista' })).not.toBeInTheDocument();

    await user.click(screen.getByText('Dividido'));
    expect(await screen.findByRole('heading', { name: 'Título vista' })).toBeInTheDocument();
    expect(screen.getByLabelText(/contenido/i)).toBeInTheDocument();
  });
});

describe('PostEditor UX: barra sticky (dirty + palabras)', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    localStorage.clear();
  });

  it('muestra recuento de palabras e indicador de cambios sin guardar', async () => {
    vi.stubGlobal('fetch', vi.fn(async () => jsonResponse(200, existingPost)));
    mockBreakpoint(true);
    renderEdit('123');

    const content = await screen.findByLabelText(/contenido/i);
    expect(await screen.findByText(/sin cambios pendientes/i)).toBeInTheDocument();

    fireEvent.change(content, { target: { value: 'uno dos tres' } });

    expect(await screen.findByText(/cambios sin guardar/i)).toBeInTheDocument();
    expect(screen.getByText(/3 palabras/i)).toBeInTheDocument();
  });

  it('tras editar un post nuevo también refleja dirty y palabras', () => {
    mockBreakpoint(true);
    renderNew();

    const content = screen.getByLabelText(/contenido/i);
    fireEvent.change(content, { target: { value: 'hola mundo' } });

    expect(screen.getByText(/cambios sin guardar/i)).toBeInTheDocument();
    expect(screen.getByText(/2 palabras/i)).toBeInTheDocument();
  });
});

describe('PostEditor UX: borrador local', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    localStorage.clear();
  });

  it('ofrece recuperar un borrador guardado al reabrir un post nuevo', async () => {
    const user = userEvent.setup();
    localStorage.setItem(
      'skribo-post-draft:new',
      JSON.stringify({ title: 'Título borrador', slug: 'borrador-slug', contentMd: 'Contenido borrador' }),
    );
    mockBreakpoint(true);
    renderNew();

    await user.click(await screen.findByRole('button', { name: /recuperar borrador/i }));

    expect(screen.getByLabelText(/^título$/i)).toHaveValue('Título borrador');
    expect(screen.getByLabelText(/slug/i)).toHaveValue('borrador-slug');
    expect(screen.getByLabelText(/contenido/i)).toHaveValue('Contenido borrador');
  });

  it('permite descartar el borrador ofrecido', async () => {
    const user = userEvent.setup();
    localStorage.setItem(
      'skribo-post-draft:new',
      JSON.stringify({ title: 'Título borrador', contentMd: 'Contenido borrador' }),
    );
    mockBreakpoint(true);
    renderNew();

    await user.click(await screen.findByRole('button', { name: /descartar borrador/i }));

    expect(screen.queryByRole('button', { name: /recuperar borrador/i })).not.toBeInTheDocument();
    expect(localStorage.getItem('skribo-post-draft:new')).toBeNull();
    expect(screen.getByLabelText(/^título$/i)).toHaveValue('');
  });

  it('autoguarda el borrador en localStorage tras editar (sin tocar el backend)', async () => {
    mockBreakpoint(true);
    renderNew();

    fireEvent.change(screen.getByLabelText(/contenido/i), {
      target: { value: 'Texto del borrador automático' },
    });

    await waitFor(
      () => {
        const raw = localStorage.getItem('skribo-post-draft:new');
        expect(raw).not.toBeNull();
        expect(JSON.parse(raw as string)).toMatchObject({
          contentMd: 'Texto del borrador automático',
        });
      },
      { timeout: 3000 },
    );
  });

  it('elimina el borrador local tras guardar correctamente', async () => {
    const user = userEvent.setup();
    localStorage.setItem(
      'skribo-post-draft:new',
      JSON.stringify({ title: 'Título borrador', slug: 'borrador-slug', contentMd: 'Contenido borrador' }),
    );
    const fetchMock = vi.fn(async () => jsonResponse(201, existingPost));
    vi.stubGlobal('fetch', fetchMock);
    mockBreakpoint(true);
    renderNew();

    await user.click(await screen.findByRole('button', { name: /recuperar borrador/i }));
    await user.click(screen.getByRole('button', { name: /^guardar$/i }));

    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();
    expect(localStorage.getItem('skribo-post-draft:new')).toBeNull();
  });

  it('avisa antes de cancelar con cambios sin guardar', async () => {
    const user = userEvent.setup();
    mockBreakpoint(true);
    renderNew();

    fireEvent.change(screen.getByLabelText(/contenido/i), { target: { value: 'Texto sin guardar' } });
    await user.click(screen.getByRole('button', { name: /cancelar/i }));

    // El guard SPA (useBlocker) muestra la confirmación; quedarse no navega.
    expect(await screen.findByRole('button', { name: 'Salir sin guardar' })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Quedarme' }));
    expect(screen.getByLabelText(/contenido/i)).toHaveValue('Texto sin guardar');
    expect(screen.queryByText('Listado de posts')).not.toBeInTheDocument();
  });
});


describe('PostEditor UX: guard de navegación SPA (useBlocker)', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
    localStorage.clear();
  });

  function renderNewDataRouter() {
    const router = createMemoryRouter(
      [
        {
          path: '/admin/posts',
          element: <div>Listado de posts</div>,
        },
        {
          path: '/admin/posts/new',
          element: (
            <>
              <Link to="/admin/posts">Ir al listado</Link>
              <PostNew />
            </>
          ),
        },
      ],
      { initialEntries: ['/admin/posts/new'] },
    );
    const utils = renderWithProviders(<RouterProvider router={router} />);
    return { ...utils, router };
  }

  it('con cambios sucios bloquea navegación SPA y permite quedarse', async () => {
    const user = userEvent.setup();
    mockBreakpoint(true);
    const { router } = renderNewDataRouter();

    const content = screen.getByLabelText(/contenido/i);
    fireEvent.change(content, { target: { value: 'hola sucio' } });
    expect(screen.getByText(/cambios sin guardar/i)).toBeInTheDocument();

    await user.click(screen.getByText('Ir al listado'));

    expect(await screen.findByText('Salir sin guardar')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/posts/new');

    await user.click(screen.getByRole('button', { name: 'Quedarme' }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/posts/new');
    });
    expect(screen.queryByText('Listado de posts')).not.toBeInTheDocument();
  });

  it('con cambios sucios permite salir y navega', async () => {
    const user = userEvent.setup();
    mockBreakpoint(true);
    const { router } = renderNewDataRouter();

    const content = screen.getByLabelText(/contenido/i);
    fireEvent.change(content, { target: { value: 'hola sucio' } });

    await user.click(screen.getByText('Ir al listado'));

    const leave = await screen.findByRole('button', { name: 'Salir sin guardar' });
    await user.click(leave);

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/posts');
    });
  });

  it('sin cambios navega sin confirmación', async () => {
    const user = userEvent.setup();
    mockBreakpoint(true);
    const { router } = renderNewDataRouter();

    // sin tocar nada
    expect(screen.getByText(/sin cambios pendientes/i)).toBeInTheDocument();

    await user.click(screen.getByText('Ir al listado'));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/posts');
    });
    expect(screen.queryByText('Salir sin guardar')).not.toBeInTheDocument();
  });

  it('guardar con cambios sucios navega al listado sin que el guard bloquee (savedRef)', async () => {
    const user = userEvent.setup();
    // POST (crear) exitoso, mismo patrón que el resto del fichero.
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => jsonResponse(201, { ...existingPost, id: '999', title: 'Mi post nuevo', slug: 'mi-post-nuevo' })),
    );
    mockBreakpoint(true);
    const { router } = renderNewDataRouter();

    await user.type(screen.getByLabelText(/^título$/i), 'Mi post nuevo');
    await user.type(screen.getByLabelText(/slug/i), 'mi-post-nuevo');
    fireEvent.change(screen.getByLabelText(/contenido/i), { target: { value: 'hola sucio' } });
    expect(screen.getByText(/cambios sin guardar/i)).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /^guardar$/i }));

    // savedRef=true antes de navigate(): useBlocker no debe interceptar.
    expect(await screen.findByText('Listado de posts')).toBeInTheDocument();
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/posts');
    });
    expect(screen.queryByText('Salir sin guardar')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Salir sin guardar' })).not.toBeInTheDocument();
  });
});
