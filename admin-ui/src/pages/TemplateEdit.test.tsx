import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter, Link, RouterProvider } from 'react-router-dom';
import TemplateEdit from './TemplateEdit';
import { renderWithProviders } from '../test/renderWithProviders';
import { BASE_EMBEDDED, BASE_V2, bodyRecord, setupFetch } from '../test/templatesMock';

function renderEdit(initialPath = '/admin/templates/base.html') {
  const router = createMemoryRouter(
    [
      {
        path: '/admin',
        element: <div>Dashboard</div>,
      },
      {
        path: '/admin/templates',
        element: <div>Lista de plantillas</div>,
      },
      {
        path: '/admin/templates/:name',
        element: (
          <>
            <Link to="/admin">Ir al dashboard</Link>
            <TemplateEdit />
          </>
        ),
      },
    ],
    { initialEntries: [initialPath] },
  );
  const utils = renderWithProviders(<RouterProvider router={router} />);
  return { ...utils, router };
}

async function openEditor(initialPath?: string): Promise<HTMLTextAreaElement> {
  renderEdit(initialPath);
  const editor = (await screen.findByLabelText(
    /Código fuente de /,
  )) as HTMLTextAreaElement;
  return editor;
}

async function openBaseEditor(): Promise<HTMLTextAreaElement> {
  const editor = await openEditor();
  await waitFor(() => expect(editor).toHaveValue(BASE_V2));
  return editor;
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('TemplateEdit: edición por :name', () => {
  it('carga el detalle por :name (incluye .html en un segmento)', async () => {
    const { calls } = setupFetch();
    const editor = await openBaseEditor();

    expect(editor).toHaveValue(BASE_V2);
    expect(
      calls.some((c) => c.method === 'GET' && c.url === '/api/admin/templates/base.html'),
    ).toBe(true);
    expect(
      calls.some(
        (c) => c.method === 'GET' && c.url === '/api/admin/templates/base.html/versions',
      ),
    ).toBe(true);
    expect(screen.getAllByText('Modificada').length).toBeGreaterThan(0);
  });

  it('muestra el HTML de la vista previa en un iframe sandboxeado con srcDoc', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openBaseEditor();

    await user.click(screen.getByRole('button', { name: 'Vista previa' }));

    const iframe = (await screen.findByTitle('Vista previa de base.html')) as HTMLIFrameElement;
    expect(iframe.getAttribute('srcdoc')).toContain(`PREVIEW:${BASE_V2}`);
    // Sin el CSS público (origen opaco del sandbox), el fondo debe ser
    // transparente y seguir el esquema del usuario, no blanco forzado.
    expect(iframe.getAttribute('srcdoc')).toContain(
      '<meta name="color-scheme" content="light dark">',
    );
    expect(iframe.getAttribute('srcdoc')).toContain('<style>html,body{background:transparent}</style>');
    expect(iframe.style.background).toBe('transparent');
    expect(iframe).toHaveAttribute('sandbox');
    await waitFor(() => {
      const preview = calls.find((c) => c.method === 'POST' && c.url.includes('/preview'));
      expect(preview).toBeDefined();
      expect(bodyRecord(preview?.body).source).toBe(BASE_V2);
    });
    expect(editor).toHaveValue(BASE_V2);
  });

  it('muestra inline el error 400 al guardar y conserva lo editado', async () => {
    const user = userEvent.setup();
    setupFetch({ failPut: true });
    const editor = await openBaseEditor();

    fireEvent.change(editor, { target: { value: 'BASE_ROTA {{' } });
    await user.click(screen.getByRole('button', { name: 'Guardar' }));

    expect(
      await screen.findByText('sintaxis MiniJinja inválida en la línea 3: etiqueta sin cerrar'),
    ).toBeInTheDocument();
    expect(editor).toHaveValue('BASE_ROTA {{');
  });

  it('muestra inline el error de la vista previa sin perder lo editado', async () => {
    const user = userEvent.setup();
    setupFetch({ failPreview: true });
    const editor = await openBaseEditor();

    fireEvent.change(editor, { target: { value: 'BASE_SIN_PREVIEW' } });
    await user.click(screen.getByRole('button', { name: 'Vista previa' }));

    expect(await screen.findByText('error de render en la vista previa')).toBeInTheDocument();
    expect(editor).toHaveValue('BASE_SIN_PREVIEW');
  });

  it('guarda con PUT incluyendo la nota y limpia el estado sucio tras guardar', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const { router } = renderEdit();
    const editor = (await screen.findByLabelText(
      'Código fuente de base.html',
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(editor).toHaveValue(BASE_V2));

    fireEvent.change(editor, { target: { value: 'BASE_V3' } });
    expect(screen.getByText('Tienes cambios sin guardar')).toBeInTheDocument();
    await user.type(screen.getByLabelText('Nota (opcional)'), 'mi cambio');
    await user.click(screen.getByRole('button', { name: 'Guardar' }));

    await waitFor(() => {
      const put = calls.find((c) => c.method === 'PUT');
      expect(put).toBeDefined();
      expect(put?.url).toBe('/api/admin/templates/base.html');
      expect(bodyRecord(put?.body)).toEqual({ source: 'BASE_V3', note: 'mi cambio' });
    });
    await waitFor(() => {
      expect(screen.queryByText('Tienes cambios sin guardar')).not.toBeInTheDocument();
    });

    // Tras guardar, el guard no debe bloquear la navegación.
    await user.click(screen.getByText('Ir al dashboard'));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin');
    });
    expect(screen.queryByRole('button', { name: 'Salir sin guardar' })).not.toBeInTheDocument();
  }, 20_000);

  it('restaura una versión anterior llamando a la API y recarga el editor', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openBaseEditor();

    await user.click(screen.getByRole('button', { name: 'Restaurar versión 1 de base.html' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, restaurar' }));

    await waitFor(() => {
      expect(
        calls.some(
          (c) =>
            c.method === 'POST' && c.url === '/api/admin/templates/base.html/versions/1/restore',
        ),
      ).toBe(true);
    });
    await waitFor(() => expect(editor).toHaveValue('BASE_V1'));
  }, 20_000);

  it('pide confirmación al restaurar con cambios locales y no restaura si se cancela', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openBaseEditor();

    fireEvent.change(editor, { target: { value: 'BASE_LOCAL_SIN_GUARDAR' } });
    await user.click(screen.getByRole('button', { name: 'Restaurar versión 1 de base.html' }));

    expect(await screen.findByText(/se descartarán/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Sí, restaurar' })).not.toBeInTheDocument();
    });
    expect(calls.some((c) => c.method === 'POST' && c.url.includes('/restore'))).toBe(false);
    expect(editor).toHaveValue('BASE_LOCAL_SIN_GUARDAR');

    await user.click(screen.getByRole('button', { name: 'Restaurar versión 1 de base.html' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, restaurar' }));

    await waitFor(() => {
      expect(
        calls.some(
          (c) =>
            c.method === 'POST' && c.url === '/api/admin/templates/base.html/versions/1/restore',
        ),
      ).toBe(true);
    });
    await waitFor(() => expect(editor).toHaveValue('BASE_V1'));
    await waitFor(() => {
      expect(screen.queryByText('Tienes cambios sin guardar')).not.toBeInTheDocument();
    });
  }, 20_000);

  it('restablece el original tras confirmar llamando a reset', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openBaseEditor();

    await user.click(screen.getByRole('button', { name: 'Restablecer original' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, restablecer' }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'POST' && c.url === '/api/admin/templates/base.html/reset'),
      ).toBe(true);
    });
    await waitFor(() => expect(editor).toHaveValue(BASE_EMBEDDED));
  }, 20_000);

  it('deshabilita «Restablecer original» y habilita «Borrar» en una ad-hoc; borra y navega a la lista', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({ seedCustomTemplate: 'landing.html' });
    const { router } = renderEdit('/admin/templates/landing.html');
    const editor = (await screen.findByLabelText(
      'Código fuente de landing.html',
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(editor).toHaveValue('SOURCE:landing.html'));

    expect(screen.getByRole('button', { name: 'Restablecer original' })).toBeDisabled();

    await user.click(screen.getByRole('button', { name: 'Borrar landing.html' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, borrar' }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'DELETE' && c.url === '/api/admin/templates/landing.html'),
      ).toBe(true);
    });
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/templates');
    });
    expect(await screen.findByText('Lista de plantillas')).toBeInTheDocument();
  }, 20_000);

  it('deshabilita «Borrar» en una plantilla por defecto', async () => {
    setupFetch();
    await openBaseEditor();
    expect(screen.getByRole('button', { name: 'Borrar base.html' })).toBeDisabled();
  });

  it('bloquea la navegación SPA con cambios sin guardar y permite quedarse o salir', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderEdit();
    const editor = (await screen.findByLabelText(
      'Código fuente de base.html',
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(editor).toHaveValue(BASE_V2));

    fireEvent.change(editor, { target: { value: 'BASE_SIN_GUARDAR' } });
    await user.click(screen.getByText('Ir al dashboard'));

    expect(await screen.findByRole('button', { name: 'Salir sin guardar' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/templates/base.html');

    await user.click(screen.getByRole('button', { name: 'Quedarme' }));
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Salir sin guardar' })).not.toBeInTheDocument();
    });
    expect(router.state.location.pathname).toBe('/admin/templates/base.html');
    await waitFor(() => expect(editor).toHaveValue('BASE_SIN_GUARDAR'));

    await user.click(screen.getByText('Ir al dashboard'));
    await user.click(await screen.findByRole('button', { name: 'Salir sin guardar' }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin');
    });
  }, 20_000);

  it('muestra el error 404 con enlace a la lista si la plantilla no existe', async () => {
    setupFetch({ failDetailFor: 'inexistente.html' });
    renderEdit('/admin/templates/inexistente.html');

    expect(await screen.findByText('no se pudo cargar inexistente.html')).toBeInTheDocument();
    const link = screen.getByRole('link', { name: /lista/i });
    expect(link).toHaveAttribute('href', '/admin/templates');
    expect(screen.queryByRole('button', { name: 'Guardar' })).not.toBeInTheDocument();
    expect(screen.queryByLabelText('Código fuente de inexistente.html')).not.toBeInTheDocument();
  }, 20_000);
});
