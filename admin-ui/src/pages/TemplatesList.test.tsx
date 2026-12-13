import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor } from '@testing-library/react';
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

    expect(calls.some((c) => c.method === 'GET' && c.url === '/api/admin/templates')).toBe(true);
  });

  it('muestra badge ad-hoc en la lista y «Default» en las embebidas', async () => {
    setupFetch({ seedCustomTemplate: 'landing.html' });
    renderList();
    expect(await screen.findByText('landing.html')).toBeInTheDocument();
    expect(screen.getAllByText('Ad-hoc')).toHaveLength(1);
    expect(screen.getAllByText('Default').length).toBeGreaterThan(0);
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
    expect(await screen.findByText('landing.html')).toBeInTheDocument();

    expect(screen.getByRole('button', { name: 'Borrar detail.html' })).toBeDisabled();
    await user.hover(screen.getByRole('button', { name: 'Borrar detail.html' }));
    expect(await screen.findByText('Plantilla por defecto')).toBeInTheDocument();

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
  }, 20_000);
});
