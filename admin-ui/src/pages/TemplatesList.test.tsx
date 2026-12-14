import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter, RouterProvider, useParams } from 'react-router-dom';
import TemplatesList from './TemplatesList';
import { renderWithProviders } from '../test/renderWithProviders';
import { setupFetch, TEMPLATE_NAMES } from '../test/templatesMock';

function TemplateEditStub() {
  const { name } = useParams();
  return <div>Editar plantilla: {name}</div>;
}

function TemplateNewStub() {
  return <div>Vista de nueva plantilla</div>;
}

function renderList(initialPath = '/admin/templates') {
  const router = createMemoryRouter(
    [
      { path: '/admin', element: <div>Dashboard</div> },
      // new ANTES de :name, igual que en router.tsx
      { path: '/admin/templates/new', element: <TemplateNewStub /> },
      { path: '/admin/templates/:name', element: <TemplateEditStub /> },
      { path: '/admin/templates', element: <TemplatesList /> },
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

describe('TemplatesList: lista de plantillas', () => {
  it('lista las 10 plantillas con badge de estado, versión y fecha', async () => {
    const { calls } = setupFetch();
    renderList();

    for (const name of TEMPLATE_NAMES) {
      expect(await screen.findByText(name)).toBeInTheDocument();
    }
    expect(screen.getAllByText('Modificada')).toHaveLength(1);
    expect(screen.getAllByText('Original')).toHaveLength(9);
    expect(screen.getByText('2026-12-12T10:00:00Z')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Editar base.html' })).toBeInTheDocument();

    expect(
      calls.some((c) => c.method === 'GET' && c.url === '/api/admin/templates?limit=10&offset=0'),
    ).toBe(true);
  });

  it('pide la primera página con limit/offset y renderiza el paginador con el total del servidor', async () => {
    const { calls } = setupFetch({ seedCustomTemplates: ['extra1.html', 'extra2.html'] });
    renderList();
    expect(await screen.findByText('detail.html')).toBeInTheDocument();

    expect(
      calls.some((c) => c.method === 'GET' && c.url === '/api/admin/templates?limit=10&offset=0'),
    ).toBe(true);
    // total=12 con pageSize=10 → páginas 1 y 2, sin página 3.
    expect(await screen.findByRole('listitem', { name: '2' })).toBeInTheDocument();
    expect(screen.queryByRole('listitem', { name: '3' })).not.toBeInTheDocument();
    // Las dos ad-hoc quedan en la segunda página (orden de inserción del mock).
    expect(screen.queryByText('extra1.html')).not.toBeInTheDocument();
  });

  it('al cambiar de página pide el siguiente offset y muestra la segunda página', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({ seedCustomTemplates: ['extra1.html', 'extra2.html'] });
    renderList();
    expect(await screen.findByText('detail.html')).toBeInTheDocument();

    const page2Btn = await screen.findByRole('listitem', { name: '2' });
    await user.click(within(page2Btn).getByText('2'));

    expect(await screen.findByText('extra1.html')).toBeInTheDocument();
    expect(screen.getByText('extra2.html')).toBeInTheDocument();
    expect(screen.queryByText('detail.html')).not.toBeInTheDocument();

    const lastGet = [...calls].reverse().find((c) => c.method === 'GET');
    expect(lastGet?.url).toContain('/api/admin/templates?');
    expect(lastGet?.url).toContain('limit=10');
    expect(lastGet?.url).toContain('offset=10');
  });

  it('muestra badge ad-hoc en la lista y «Default» en las embebidas', async () => {
    const user = userEvent.setup();
    setupFetch({ seedCustomTemplate: 'landing.html' });
    renderList();
    expect(await screen.findByText('detail.html')).toBeInTheDocument();
    // En la página 1 todas son embebidas → badge «Default».
    expect(screen.getAllByText('Default').length).toBeGreaterThan(0);
    // landing.html es la 11ª (total=11): queda en la página 2 con pageSize=10.
    const page2Btn = await screen.findByRole('listitem', { name: '2' });
    await user.click(within(page2Btn).getByText('2'));
    expect(await screen.findByText('landing.html')).toBeInTheDocument();
    expect(screen.getAllByText('Ad-hoc')).toHaveLength(1);
  });

  it('«Nueva» navega a /admin/templates/new', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderList();
    expect(await screen.findByText('detail.html')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /^Nueva$/ }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/templates/new');
    });
    expect(await screen.findByText('Vista de nueva plantilla')).toBeInTheDocument();
  }, 20_000);

  it('«Editar» navega a /admin/templates/:name con el nombre en un segmento', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderList();
    expect(await screen.findByText('detail.html')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Editar base.html' }));

    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/templates/base.html');
    });
    expect(await screen.findByText('Editar plantilla: base.html')).toBeInTheDocument();
  }, 20_000);

  it('Borrar está deshabilitado en una default y funciona con confirmación en una ad-hoc', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({ seedCustomTemplate: 'landing.html' });
    renderList();
    expect(await screen.findByText('detail.html')).toBeInTheDocument();

    expect(screen.getByRole('button', { name: 'Borrar detail.html' })).toBeDisabled();
    await user.hover(screen.getByRole('button', { name: 'Borrar detail.html' }));
    expect(await screen.findByText('Plantilla por defecto')).toBeInTheDocument();

    // landing.html es la única de la página 2 (total=11, pageSize=10).
    const page2Btn = await screen.findByRole('listitem', { name: '2' });
    await user.click(within(page2Btn).getByText('2'));
    expect(await screen.findByText('landing.html')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Borrar landing.html' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, borrar' }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'DELETE' && c.url === '/api/admin/templates/landing.html'),
      ).toBe(true);
    });
    await waitFor(() => {
      expect(screen.queryByText('landing.html')).not.toBeInTheDocument();
    });
    // Al quedar vacía la página 2, retrocede a la página anterior (offset=0).
    await waitFor(() => {
      expect(screen.getByText('detail.html')).toBeInTheDocument();
    });
    const lastGet = [...calls].reverse().find((c) => c.method === 'GET');
    expect(lastGet?.url).toContain('offset=0');
  }, 20_000);
});
