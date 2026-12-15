import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter, Link, RouterProvider } from 'react-router-dom';
import CssThemeEdit from './CssThemeEdit';
import { renderWithProviders } from '../test/renderWithProviders';
import { CLARETE_CSS, CLARETE_V1_CSS, CLARETE_EMBEDDED_SOURCE, TRAVERTINO_CSS, setupFetch, bodyRecord } from '../test/cssThemesMock';

function renderEdit(initialPath = '/admin/css-themes/clarete') {
  const router = createMemoryRouter(
    [
      {
        path: '/admin',
        element: <div>Dashboard</div>,
      },
      {
        path: '/admin/css-themes',
        element: <div>Lista de temas CSS</div>,
      },
      {
        path: '/admin/css-themes/:name',
        element: (
          <>
            <Link to="/admin">Ir al dashboard</Link>
            <CssThemeEdit />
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
    /CSS de /,
  )) as HTMLTextAreaElement;
  return editor;
}

async function openClareteEditor(): Promise<HTMLTextAreaElement> {
  const editor = await openEditor();
  await waitFor(() => expect(editor).toHaveValue(CLARETE_CSS));
  return editor;
}

async function openTravertinoEditor(): Promise<HTMLTextAreaElement> {
  const editor = await openEditor('/admin/css-themes/travertino');
  await waitFor(() => expect(editor).toHaveValue(TRAVERTINO_CSS));
  return editor;
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('CssThemeEdit: edición por :name', () => {
  it('carga el detalle por :name (incluye guiones en un segmento)', async () => {
    const { calls } = setupFetch();
    const editor = await openClareteEditor();

    expect(editor).toHaveValue(CLARETE_CSS);
    expect(
      calls.some((c) => c.method === 'GET' && c.url === '/api/admin/css/clarete'),
    ).toBe(true);
    expect(
      calls.some(
        (c) => c.method === 'GET' && c.url === '/api/admin/css/clarete/versions',
      ),
    ).toBe(true);
    expect(screen.getByText('Activo')).toBeInTheDocument();
    expect(screen.getByText('Embebido')).toBeInTheDocument();
    expect(screen.getAllByText(/Versión 3/).length).toBeGreaterThan(0);
  });

  it('muestra el CSS de la vista previa en un iframe sandboxeado con srcDoc', async () => {
    const user = userEvent.setup();
    setupFetch();
    const editor = await openClareteEditor();

    await user.click(screen.getByRole('button', { name: 'Vista previa' }));

    const iframe = (await screen.findByTitle('Vista previa de clarete')) as HTMLIFrameElement;
    expect(iframe.getAttribute('srcdoc')).toContain(CLARETE_CSS);
    expect(iframe.getAttribute('srcdoc')).toContain('h1');
    expect(iframe.getAttribute('srcdoc')).toContain('Título de ejemplo');
    expect(iframe.style.background).toBe('transparent');
    expect(iframe).toHaveAttribute('sandbox', '');
    expect(editor).toHaveValue(CLARETE_CSS);
  });

  it('muestra inline el error 400 al guardar y conserva lo editado', async () => {
    const user = userEvent.setup();
    setupFetch({ failPut: true });
    const editor = await openClareteEditor();

    fireEvent.change(editor, { target: { value: 'CSS ROTO {{' } });
    await user.click(screen.getByRole('button', { name: 'Guardar' }));

    expect(
      await screen.findByText('CSS inválido'),
    ).toBeInTheDocument();
    expect(editor).toHaveValue('CSS ROTO {{');
  });

  it('guarda con PUT incluyendo la nota y limpia el estado sucio tras guardar', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const { router } = renderEdit();
    const editor = (await screen.findByLabelText(
      'CSS de clarete',
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(editor).toHaveValue(CLARETE_CSS));

    fireEvent.change(editor, { target: { value: 'CSS_V4' } });
    expect(screen.getByText('Tienes cambios sin guardar')).toBeInTheDocument();
    await user.type(screen.getByLabelText('Nota (opcional)'), 'mi cambio');
    await user.click(screen.getByRole('button', { name: 'Guardar' }));

    await waitFor(() => {
      const put = calls.find((c) => c.method === 'PUT');
      expect(put).toBeDefined();
      expect(put?.url).toBe('/api/admin/css/clarete');
      expect(bodyRecord(put?.body)).toEqual({ css_content: 'CSS_V4', note: 'mi cambio' });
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

  it('restaura una versión anterior llamando a la API y recarga el editor con el contenido real', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openClareteEditor();

    // Distinto al actual (v3): si el mock no aplica `source`, fallará aquí.
    expect(editor).toHaveValue(CLARETE_CSS);

    await user.click(screen.getByRole('button', { name: 'Restaurar versión 1 de clarete' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, restaurar' }));

    await waitFor(() => {
      expect(
        calls.some(
          (c) =>
            c.method === 'POST' && c.url === '/api/admin/css/clarete/versions/1/restore',
        ),
      ).toBe(true);
    });
    await waitFor(() => expect(editor).toHaveValue(CLARETE_V1_CSS));
  }, 20_000);

  it('bloquea guardar con CSS vacío y no llama a la API', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openClareteEditor();

    fireEvent.change(editor, { target: { value: '   ' } });
    await user.click(screen.getByRole('button', { name: 'Guardar' }));

    expect(await screen.findByText('El CSS no puede estar vacío')).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'PUT')).toBe(false);
  }, 20_000);

  it('muestra el «Original embebido» desde embedded_source, distinto del CSS actual', async () => {
    setupFetch();
    const editor = await openClareteEditor();

    const embedded = screen.getByLabelText(/Original embebido de clarete/) as HTMLTextAreaElement;
    expect(embedded).toHaveValue(CLARETE_EMBEDDED_SOURCE);
    expect(embedded.value).not.toBe(editor.value);
  }, 20_000);

  it('en un tema ad-hoc (embedded_source null) no muestra el bloque «Original embebido»', async () => {
    setupFetch({ seedCustomTheme: 'tema-adhoc' });
    renderEdit('/admin/css-themes/tema-adhoc');
    const editor = (await screen.findByLabelText(
      'CSS de tema-adhoc',
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(editor).toHaveValue('/* tema-adhoc */'));

    expect(screen.queryByLabelText(/Original embebido de tema-adhoc/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Original embebido: No disponible/)).not.toBeInTheDocument();
  }, 20_000);

  it('pide confirmación antes de activar con cambios sin guardar; si se cancela, no activa ni recarga', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openTravertinoEditor();

    fireEvent.change(editor, { target: { value: 'CSS_TRAV_LOCAL' } });
    await user.click(screen.getByRole('button', { name: 'Activar travertino' }));

    expect(await screen.findByText(/se descartarán al recargar/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Quedarme' }));

    await waitFor(() => {
      expect(screen.queryByText(/se descartarán al recargar/)).not.toBeInTheDocument();
    });
    expect(calls.some((c) => c.method === 'POST' && c.url.includes('/activate'))).toBe(false);
    expect(editor).toHaveValue('CSS_TRAV_LOCAL');
  }, 20_000);

  it('activa con cambios sin guardar tras confirmar y recarga el editor', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openTravertinoEditor();

    fireEvent.change(editor, { target: { value: 'CSS_TRAV_LOCAL' } });
    await user.click(screen.getByRole('button', { name: 'Activar travertino' }));
    await user.click(await screen.findByRole('button', { name: 'Descartar y activar' }));

    await waitFor(() => {
      expect(
        calls.some(
          (c) => c.method === 'POST' && c.url === '/api/admin/css/travertino/activate',
        ),
      ).toBe(true);
    });
    await waitFor(() => expect(editor).toHaveValue(TRAVERTINO_CSS));
  }, 20_000);

  it('pide confirmación al restaurar con cambios locales y no restaura si se cancela', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openClareteEditor();

    fireEvent.change(editor, { target: { value: 'CSS_LOCAL_SIN_GUARDAR' } });
    await user.click(screen.getByRole('button', { name: 'Restaurar versión 1 de clarete' }));

    expect(await screen.findByText(/se descartarán/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Sí, restaurar' })).not.toBeInTheDocument();
    });
    expect(calls.some((c) => c.method === 'POST' && c.url.includes('/restore'))).toBe(false);
    expect(editor).toHaveValue('CSS_LOCAL_SIN_GUARDAR');

    await user.click(screen.getByRole('button', { name: 'Restaurar versión 1 de clarete' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, restaurar' }));

    await waitFor(() => {
      expect(
        calls.some(
          (c) =>
            c.method === 'POST' && c.url === '/api/admin/css/clarete/versions/1/restore',
        ),
      ).toBe(true);
    });
    await waitFor(() => expect(editor).toHaveValue(CLARETE_V1_CSS));
    await waitFor(() => {
      expect(screen.queryByText('Tienes cambios sin guardar')).not.toBeInTheDocument();
    });
  }, 20_000);

  it('restablece el original tras confirmar llamando a reset (solo embebido)', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openClareteEditor();

    // Modificar antes: si reset fuera un no-op, seguiría viendo el CSS local.
    fireEvent.change(editor, { target: { value: 'CSS_MODIFICADO_ANTES_DE_RESET' } });
    await user.click(screen.getByRole('button', { name: 'Restablecer original' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, restablecer' }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'POST' && c.url === '/api/admin/css/clarete/reset'),
      ).toBe(true);
    });
    await waitFor(() => expect(editor).toHaveValue(CLARETE_EMBEDDED_SOURCE));

    // La entrada de historial creada por reset (v4) conserva el original
    // embebido: si guardara la v1, restaurar v4 dejaría CLARETE_V1_CSS.
    fireEvent.change(editor, { target: { value: 'CSS_TRAS_RESET' } });
    await user.click(await screen.findByRole('button', { name: 'Restaurar versión 4 de clarete' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, restaurar' }));
    await waitFor(() => expect(editor).toHaveValue(CLARETE_EMBEDDED_SOURCE));
  }, 20_000);

  it('deshabilita «Restablecer original» en una ad-hoc; habilita «Borrar» en ad-hoc', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({ seedCustomTheme: 'tema-adhoc' });
    const { router } = renderEdit('/admin/css-themes/tema-adhoc');
    const editor = (await screen.findByLabelText(
      'CSS de tema-adhoc',
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(editor).toHaveValue('/* tema-adhoc */'));

    // Restablecer original deshabilitado para ad-hoc
    expect(screen.getByRole('button', { name: 'Restablecer original' })).toBeDisabled();

    await user.click(screen.getByRole('button', { name: 'Borrar tema-adhoc' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, borrar' }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'DELETE' && c.url === '/api/admin/css/tema-adhoc'),
      ).toBe(true);
    });
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/css-themes');
    });
    expect(await screen.findByText('Lista de temas CSS')).toBeInTheDocument();
  }, 20_000);

  it('deshabilita «Borrar» en un tema embebido (global)', async () => {
    setupFetch();
    await openClareteEditor();
    expect(screen.getByRole('button', { name: 'Borrar clarete' })).toBeDisabled();
  });

  it('activa un tema inactivo vía POST .../activate y recarga', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    await openTravertinoEditor(); // travertino está inactivo

    await user.click(screen.getByRole('button', { name: 'Activar travertino' }));

    await waitFor(() => {
      expect(
        calls.some(
          (c) => c.method === 'POST' && c.url === '/api/admin/css/travertino/activate',
        ),
      ).toBe(true);
    });
    expect(await screen.findByText(/tema css activado/i)).toBeInTheDocument();
  }, 20_000);

  it('deshabilita «Activar» en un tema ya activo', async () => {
    setupFetch();
    await openClareteEditor(); // clarete está activo
    expect(screen.getByRole('button', { name: 'Activar clarete' })).toBeDisabled();
  });

  it('bloquea la navegación SPA con cambios sin guardar y permite quedarse o salir', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderEdit();
    const editor = (await screen.findByLabelText(
      'CSS de clarete',
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(editor).toHaveValue(CLARETE_CSS));

    fireEvent.change(editor, { target: { value: 'CSS_SIN_GUARDAR' } });
    await user.click(screen.getByText('Ir al dashboard'));

    expect(await screen.findByRole('button', { name: 'Salir sin guardar' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/css-themes/clarete');

    await user.click(screen.getByRole('button', { name: 'Quedarme' }));
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Salir sin guardar' })).not.toBeInTheDocument();
    });
    expect(router.state.location.pathname).toBe('/admin/css-themes/clarete');
    await waitFor(() => expect(editor).toHaveValue('CSS_SIN_GUARDAR'));

    await user.click(screen.getByText('Ir al dashboard'));
    await user.click(await screen.findByRole('button', { name: 'Salir sin guardar' }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin');
    });
  }, 20_000);

  it('muestra el error 404 con enlace a la lista si el tema no existe', async () => {
    setupFetch({ failDetailFor: 'inexistente' });
    renderEdit('/admin/css-themes/inexistente');

    expect(await screen.findByText('no se pudo cargar inexistente')).toBeInTheDocument();
    const link = screen.getByRole('link', { name: /lista/i });
    expect(link).toHaveAttribute('href', '/admin/css-themes');
    expect(screen.queryByRole('button', { name: 'Guardar' })).not.toBeInTheDocument();
    expect(screen.queryByLabelText('CSS de inexistente')).not.toBeInTheDocument();
  }, 20_000);
});