import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter, RouterProvider, useParams } from 'react-router-dom';
import CssThemesList from './CssThemesList';
import { renderWithProviders } from '../test/renderWithProviders';
import { setupFetch, CSS_THEME_NAMES } from '../test/cssThemesMock';

function CssThemeEditStub() {
  const { name } = useParams();
  return <div>Editar tema CSS: {name}</div>;
}

function CssThemeNewStub() {
  return <div>Vista de nuevo tema CSS</div>;
}

function renderList(initialPath = '/admin/css-themes') {
  const router = createMemoryRouter(
    [
      { path: '/admin', element: <div>Dashboard</div> },
      { path: '/admin/css-themes/new', element: <CssThemeNewStub /> },
      { path: '/admin/css-themes/:name', element: <CssThemeEditStub /> },
      { path: '/admin/css-themes', element: <CssThemesList /> },
    ],
    { initialEntries: [initialPath] },
  );
  const utils = renderWithProviders(<RouterProvider router={router} />);
  return { ...utils, router };
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('CssThemesList: lista de temas CSS', () => {
  it('renderiza la lista con datos mock y badges de estado/embebido', async () => {
    const { calls } = setupFetch();
    renderList();

    for (const name of CSS_THEME_NAMES) {
      expect(await screen.findByText(name)).toBeInTheDocument();
    }
    expect(screen.getByText('Activo')).toBeInTheDocument();
    expect(screen.getByText('Inactivo')).toBeInTheDocument();
    expect(screen.getAllByText('Embebido')).toHaveLength(2);
    expect(screen.getByText('Tema por defecto')).toBeInTheDocument();
    expect(screen.getByText('Tema claro editorial')).toBeInTheDocument();
    expect(screen.getByText('2026-12-12T10:00:00Z')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Ver clarete' })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Editar clarete' })).toBeInTheDocument();

    expect(
      calls.some((c) => c.method === 'GET' && c.url === '/api/admin/css?limit=10&offset=0'),
    ).toBe(true);
  });

  it('pide la primera página con limit/offset y renderiza el paginador con el total del servidor', async () => {
    const { calls } = setupFetch({ seedCustomThemes: ['tema-extra1', 'tema-extra2'] });
    renderList();
    expect(await screen.findByText('clarete')).toBeInTheDocument();

    expect(
      calls.some((c) => c.method === 'GET' && c.url === '/api/admin/css?limit=10&offset=0'),
    ).toBe(true);
    // total=4 con pageSize=10 → 1 página, sin página 2.
    expect(screen.queryByRole('listitem', { name: '2' })).not.toBeInTheDocument();
  });

  it('al cambiar de página pide el siguiente offset y muestra la segunda página', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({ seedCustomThemes: Array(12).fill(0).map((_, i) => `tema-${i + 1}`) });
    renderList();
    expect(await screen.findByText('clarete')).toBeInTheDocument();

    // Cambiar a página 2
    const page2Btn = await screen.findByRole('listitem', { name: '2' });
    await user.click(within(page2Btn).getByText('2'));

    expect(await screen.findByText('tema-9')).toBeInTheDocument();
    expect(screen.getByText('tema-10')).toBeInTheDocument();

    const lastGet = [...calls].reverse().find((c) => c.method === 'GET');
    expect(lastGet?.url).toContain('/api/admin/css?');
    expect(lastGet?.url).toContain('limit=10');
    expect(lastGet?.url).toContain('offset=10');
  });

  it('«Nuevo» navega a /admin/css-themes/new', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderList();
    expect(await screen.findByText('clarete')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /Nuevo tema CSS/ }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/css-themes/new');
    });
    expect(await screen.findByText('Vista de nuevo tema CSS')).toBeInTheDocument();
  }, 20_000);

  it('«Editar» navega a /admin/css-themes/:name con el nombre en un segmento (sin acción «Ver» redundante)', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderList();
    expect(await screen.findByText('clarete')).toBeInTheDocument();

    expect(screen.queryByRole('button', { name: 'Ver clarete' })).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Editar clarete' }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/css-themes/clarete');
    });
    expect(await screen.findByText('Editar tema CSS: clarete')).toBeInTheDocument();
  }, 20_000);

  it('Activar está deshabilitado en tema ya activo y funciona en inactivo', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderList();
    expect(await screen.findByText('travertino')).toBeInTheDocument();

    // clarete ya está activo → botón deshabilitado
    expect(screen.getByRole('button', { name: 'Activar clarete' })).toBeDisabled();
    // travertino inactivo → botón habilitado
    expect(screen.getByRole('button', { name: 'Activar travertino' })).not.toBeDisabled();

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

  it('Borrar está deshabilitado en embebido (global) y funciona con confirmación en ad-hoc', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({ seedCustomTheme: 'tema-adhoc' });
    renderList();
    expect(await screen.findByText('clarete')).toBeInTheDocument();

    // clarete es embebido → botón deshabilitado con tooltip
    expect(screen.getByRole('button', { name: 'Borrar clarete' })).toBeDisabled();
    await user.hover(screen.getByRole('button', { name: 'Borrar clarete' }));
    expect(await screen.findByText('Tema embebido: no se puede borrar')).toBeInTheDocument();

    // tema-adhoc es ad-hoc y está en la página 2 (total=3 con pageSize=10 → 1 página, wait)
    // Esperar a que aparezca el tema ad-hoc
    await waitFor(() => {
      expect(screen.getByText('tema-adhoc')).toBeInTheDocument();
    });
    expect(screen.getByRole('button', { name: 'Borrar tema-adhoc' })).not.toBeDisabled();

    await user.click(screen.getByRole('button', { name: 'Borrar tema-adhoc' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, borrar' }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'DELETE' && c.url === '/api/admin/css/tema-adhoc'),
      ).toBe(true);
    });
    await waitFor(() => {
      expect(screen.queryByText('tema-adhoc')).not.toBeInTheDocument();
    });
  }, 20_000);
});