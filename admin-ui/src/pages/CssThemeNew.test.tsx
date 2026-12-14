import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter, Link, RouterProvider, useParams } from 'react-router-dom';
import CssThemeNew from './CssThemeNew';
import { renderWithProviders } from '../test/renderWithProviders';
import { setupFetch, bodyRecord } from '../test/cssThemesMock';

function CssThemeEditStub() {
  const { name } = useParams();
  return <div>Editar tema CSS: {name}</div>;
}

function renderNew() {
  const router = createMemoryRouter(
    [
      { path: '/admin', element: <div>Dashboard</div> },
      { path: '/admin/css-themes', element: <div>Lista de temas CSS</div> },
      {
        path: '/admin/css-themes/new',
        element: (
          <>
            <Link to="/admin/css-themes">Ir a la lista</Link>
            <CssThemeNew />
          </>
        ),
      },
      { path: '/admin/css-themes/:name', element: <CssThemeEditStub /> },
    ],
    { initialEntries: ['/admin/css-themes/new'] },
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

describe('CssThemeNew: creación de tema CSS', () => {
  it('valida el nombre en cliente y no llama a la API si es inválido', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderNew();

    // Nombre con mayúsculas (inválido)
    await user.type(await screen.findByLabelText(/^Nombre$/), 'Mi-Tema');
    await user.click(screen.getByRole('button', { name: /^Guardar$/ }));

    expect(
      await screen.findByText(/Nombre no válido: usa minúsculas/),
    ).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'POST')).toBe(false);
  }, 20_000);

  it('valida el nombre "active" como reservado', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'active');
    await user.click(screen.getByRole('button', { name: /^Guardar$/ }));

    expect(
      await screen.findByText(/Nombre no válido: usa minúsculas/),
    ).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'POST')).toBe(false);
  }, 20_000);

  it('muestra la vista previa en un iframe con sandbox vacío y srcDoc con el CSS', async () => {
    const user = userEvent.setup();
    setupFetch();
    renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'mi-tema');
    fireEvent.change(await screen.findByLabelText('CSS'), {
      target: { value: 'body { color: red; }' },
    });

    await user.click(screen.getByRole('tab', { name: 'Vista previa' }));
    await user.click(await screen.findByRole('button', { name: 'Generar vista previa' }));

    const iframe = (await screen.findByTitle('Vista previa del tema CSS')) as HTMLIFrameElement;
    expect(iframe).toHaveAttribute('sandbox', '');
    expect(iframe.getAttribute('srcdoc')).toContain('color: red');
  }, 20_000);

  it('crea vía POST y navega a /admin/css-themes/{name}', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const { router } = renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'mi-tema');
    await user.type(
      await screen.findByLabelText('Nota (opcional)'),
      'Mi tema personalizado',
    );
    fireEvent.change(await screen.findByLabelText('CSS'), {
      target: { value: 'body { color: red; }' },
    });
    await user.click(screen.getByRole('button', { name: /^Guardar$/ }));

    await waitFor(() => {
      const post = calls.find((c) => c.method === 'POST' && c.url === '/api/admin/css');
      expect(post).toBeDefined();
      expect(bodyRecord(post?.body).name).toBe('mi-tema');
      expect(String(bodyRecord(post?.body).css_content)).toContain('color: red');
      expect(String(bodyRecord(post?.body).note)).toBe('Mi tema personalizado');
      expect(bodyRecord(post?.body).description).toBeUndefined();
    });
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/css-themes/mi-tema');
    });
    expect(await screen.findByText('Editar tema CSS: mi-tema')).toBeInTheDocument();
  }, 20_000);

  it('muestra inline el error 409 si el nombre ya existe', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'clarete');
    fireEvent.change(await screen.findByLabelText('CSS'), {
      target: { value: 'body { color: blue; }' },
    });
    await user.click(screen.getByRole('button', { name: /^Guardar$/ }));

    expect(await screen.findByText('ya existe un tema CSS con ese nombre')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/css-themes/new');
  }, 20_000);

  it('muestra inline el error 400 si el CSS está vacío', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'nuevo-tema');
    fireEvent.change(await screen.findByLabelText('CSS'), {
      target: { value: '' },
    });
    await user.click(screen.getByRole('button', { name: /^Guardar$/ }));

    expect(await screen.findByText('El CSS es obligatorio')).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/css-themes/new');
  }, 20_000);

  it('muestra inline el error 400 devuelto por la API al crear', async () => {
    const user = userEvent.setup();
    setupFetch({ failCreate: true });
    const { router } = renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'landing');
    fireEvent.change(await screen.findByLabelText('CSS'), {
      target: { value: 'body { color: red; }' },
    });
    await user.click(screen.getByRole('button', { name: /^Guardar$/ }));

    expect(
      await screen.findByText('error del servidor al crear el tema CSS'),
    ).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/css-themes/new');
  }, 20_000);

  it('bloquea la navegación SPA con cambios sin guardar y permite quedarse o salir', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderNew();

    await user.type(await screen.findByLabelText(/^Nombre$/), 'mi-tema');
    await user.click(screen.getByText('Ir a la lista'));

    expect(await screen.findByRole('button', { name: 'Salir sin guardar' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/css-themes/new');

    await user.click(screen.getByRole('button', { name: 'Quedarme' }));
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Salir sin guardar' })).not.toBeInTheDocument();
    });
    expect(router.state.location.pathname).toBe('/admin/css-themes/new');

    await user.click(screen.getByText('Ir a la lista'));
    await user.click(await screen.findByRole('button', { name: 'Salir sin guardar' }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin/css-themes');
    });
  }, 20_000);
});