import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter, Link, RouterProvider, useParams } from 'react-router-dom';
import TemplateNew from './TemplateNew';
import { renderWithProviders } from '../test/renderWithProviders';
import { bodyRecord, setupFetch } from '../test/templatesMock';

function TemplateEditStub() {
  const { name } = useParams();
  return <div>Editar plantilla: {name}</div>;
}

function renderNew() {
  const router = createMemoryRouter(
    [
      { path: '/admin', element: <div>Dashboard</div> },
      { path: '/admin/templates', element: <div>Lista de plantillas</div> },
      {
        path: '/admin/templates/new',
        element: (
          <>
            <Link to="/admin/templates">Ir a la lista</Link>
            <TemplateNew />
          </>
        ),
      },
      { path: '/admin/templates/:name', element: <TemplateEditStub /> },
    ],
    { initialEntries: ['/admin/templates/new'] },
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

describe('TemplateNew: creación de plantilla', () => {
  it('valida el nombre en cliente y no llama a la API si es inválido', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'Landing.HTML');
    await user.click(screen.getByRole('button', { name: /^Guardar$/ }));

    expect(
      await screen.findByText(/Nombre no válido: usa minúsculas.*\.html/),
    ).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'POST')).toBe(false);
  }, 20_000);

  it('crea vía POST y navega a /admin/templates/{name}', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const { router } = renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'landing.html');
    await user.type(
      await screen.findByLabelText('Código fuente inicial'),
      'CONTENIDO_INICIAL',
    );
    await user.click(screen.getByRole('button', { name: /^Guardar$/ }));

    await waitFor(() => {
      const post = calls.find((c) => c.method === 'POST' && c.url === '/api/admin/templates');
      expect(post).toBeDefined();
      expect(bodyRecord(post?.body).name).toBe('landing.html');
      expect(String(bodyRecord(post?.body).source)).toContain('CONTENIDO_INICIAL');
    });
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/templates/landing.html');
    });
    expect(await screen.findByText('Editar plantilla: landing.html')).toBeInTheDocument();
  }, 20_000);

  it('muestra inline el error 409 si el nombre ya existe', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'base.html');
    await user.click(screen.getByRole('button', { name: /^Guardar$/ }));

    expect(await screen.findByText('ya existe una plantilla con ese nombre')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/templates/new');
  }, 20_000);

  it('muestra inline el error 400 devuelto por la API al crear', async () => {
    const user = userEvent.setup();
    setupFetch({ failCreate: true });
    const { router } = renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'landing.html');
    await user.click(screen.getByRole('button', { name: /^Guardar$/ }));

    expect(
      await screen.findByText('error del servidor al crear la plantilla'),
    ).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/templates/new');
  }, 20_000);

  it('bloquea la navegación SPA con cambios sin guardar y permite quedarse o salir', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'landing.html');
    await user.click(screen.getByText('Ir a la lista'));

    expect(await screen.findByRole('button', { name: 'Salir sin guardar' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/templates/new');

    await user.click(screen.getByRole('button', { name: 'Quedarme' }));
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Salir sin guardar' })).not.toBeInTheDocument();
    });
    expect(router.state.location.pathname).toBe('/admin/templates/new');

    await user.click(screen.getByText('Ir a la lista'));
    await user.click(await screen.findByRole('button', { name: 'Salir sin guardar' }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/templates');
    });
  }, 20_000);
});
