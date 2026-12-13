import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Grid } from 'antd';
import App from './App.tsx';
import { createMemoryAppRouter } from './router.tsx';
import { renderWithProviders } from './test/renderWithProviders.tsx';

function mockBreakpoint(breakpoints: Partial<Record<string, boolean>>) {
  vi.spyOn(Grid, 'useBreakpoint').mockReturnValue(breakpoints as never);
}

describe('App (vista según sesión)', () => {
  const originalLocation = window.location;

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
    // Restablece matchMedia: unstubAllGlobals lo elimina y antd (useBreakpoint/Grid)
    // lo necesita. El valor por defecto simula viewport móvil (matches=false).
    const matchMediaMock = vi.fn().mockImplementation((query: string) => ({
      matches: false,
      media: query,
      onchange: null,
      addListener: vi.fn(),
      removeListener: vi.fn(),
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
      dispatchEvent: vi.fn(),
    }));
    Object.defineProperty(window, 'matchMedia', { writable: true, value: matchMediaMock });
    vi.stubGlobal('matchMedia', matchMediaMock);
    Object.defineProperty(window, 'location', {
      writable: true,
      configurable: true,
      value: originalLocation,
    });
  });

  it('muestra un spinner mientras se comprueba la sesión (loading)', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise<Response>(() => {})),
    );

    renderWithProviders(
      <App router={createMemoryAppRouter(['/admin'])} />,
    );

    expect(
      screen.getByRole('status', { name: /cargando sesión/i }),
    ).toBeInTheDocument();
  });

  it('muestra Login cuando no hay sesión (401)', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(
        () =>
          Promise.resolve({
            ok: false,
            status: 401,
            json: () => Promise.resolve({ error: 'unauthorized' }),
          }) as Promise<Response>,
      ),
    );

    renderWithProviders(
      <App router={createMemoryAppRouter(['/admin'])} />,
    );

    expect(
      await screen.findByRole('button', {
        name: /iniciar sesión con pocket id/i,
      }),
    ).toBeInTheDocument();
  });

  it('muestra el layout admin con email y logout cuando hay sesión (200)', async () => {
    mockBreakpoint({ md: true });
    const user = userEvent.setup();
    vi.stubGlobal(
      'fetch',
      vi.fn(
        () =>
          Promise.resolve({
            ok: true,
            status: 200,
            json: () => Promise.resolve({ email: 'admin@ejemplo.com' }),
          }) as Promise<Response>,
      ),
    );
    Object.defineProperty(window, 'location', {
      writable: true,
      configurable: true,
      value: { ...originalLocation, href: '' },
    });

    renderWithProviders(
      <App router={createMemoryAppRouter(['/admin'])} />,
    );

    expect(
      await screen.findByText('admin@ejemplo.com'),
    ).toBeInTheDocument();
    expect(
      screen.getByText(/panel de control del administrador/i),
    ).toBeInTheDocument();
    // Heading semántico sr-only de Dashboard (no visible, sí en el árbol de accesibilidad).
    expect(screen.getByRole('heading', { name: /dashboard/i })).toBeInTheDocument();

    // El logout vive en el dropdown de usuario (cambio de UX admin-theme).
    await user.click(
      screen.getByRole('button', { name: /admin@ejemplo.com/i }),
    );
    await user.click(
      await screen.findByRole('menuitem', { name: /cerrar sesión/i }),
    );

    expect(window.location.href).toBe('/auth/oidc/logout');
  });

  it('sigue mostrando SetupWizard en /admin/setup sin pedir sesión', async () => {
    const fetchMock = vi.fn(() => new Promise<Response>(() => {}));
    vi.stubGlobal('fetch', fetchMock);
    Object.defineProperty(window, 'location', {
      writable: true,
      configurable: true,
      value: { ...originalLocation, href: '', pathname: '/admin/setup' },
    });

    renderWithProviders(
      <App router={createMemoryAppRouter(['/admin/setup'])} />,
    );

    expect(
      await screen.findByRole('heading', { name: /configuración inicial/i }),
    ).toBeInTheDocument();
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('en error de red en carga inicial muestra estado de error/reintento (no Login)', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.reject(new Error('sin conexión'))),
    );

    renderWithProviders(
      <App router={createMemoryAppRouter(['/admin'])} />,
    );

    expect(await screen.findByRole('alert')).toHaveTextContent(/no se pudo comprobar la sesión/i);
    expect(screen.getByRole('button', { name: /reintentar/i })).toBeInTheDocument();
    expect(
      screen.queryByRole('button', { name: /iniciar sesión con pocket id/i }),
    ).not.toBeInTheDocument();
  });

  it('abre el Drawer móvil con "Abrir menú" ocultando el trigger en escritorio', async () => {
    const user = userEvent.setup();
    // Simular móvil: breakpoint md=false (el layout decide por Grid.useBreakpoint()).
    mockBreakpoint({ md: false });
    vi.stubGlobal(
      'fetch',
      vi.fn(
        () =>
          Promise.resolve({
            ok: true,
            status: 200,
            json: () => Promise.resolve({ email: 'admin@ejemplo.com' }),
          }) as Promise<Response>,
      ),
    );

    renderWithProviders(
      <App router={createMemoryAppRouter(['/admin'])} />,
    );

    const trigger = await screen.findByRole('button', { name: /abrir menú/i });
    expect(trigger).toBeInTheDocument();

    await user.click(trigger);

    // En móvil el menú lateral se abre y el logout sigue accesible en el
    // dropdown de usuario del header (UX admin-theme).
    expect(await screen.findByRole('menuitem', { name: /dashboard/i })).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: /admin@ejemplo.com/i }));
    expect(await screen.findByText('Cerrar sesión')).toBeInTheDocument();
  });

  it('en escritorio no muestra navegación duplicada: sin trigger hamburguesa y un único control de usuario', async () => {
    // Escritorio: breakpoint md=true
    mockBreakpoint({ md: true });
    vi.stubGlobal(
      'fetch',
      vi.fn(
        () =>
          Promise.resolve({
            ok: true,
            status: 200,
            json: () => Promise.resolve({ email: 'admin@ejemplo.com' }),
          }) as Promise<Response>,
      ),
    );

    renderWithProviders(
      <App router={createMemoryAppRouter(['/admin'])} />,
    );

    expect(await screen.findByText('admin@ejemplo.com')).toBeInTheDocument();
    // Sin trigger de menú móvil en escritorio
    expect(screen.queryByRole('button', { name: /abrir menú/i })).not.toBeInTheDocument();
    // Navegación no duplicada: un único trigger de usuario (dropdown).
    expect(screen.getAllByRole('button', { name: /admin@ejemplo.com/i })).toHaveLength(1);
    expect(screen.getAllByText('admin@ejemplo.com')).toHaveLength(1);
  });
});
