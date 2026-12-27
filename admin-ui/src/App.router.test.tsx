import { screen, act } from '@testing-library/react';
import App from './App.tsx';
import { createMemoryAppRouter } from './router.tsx';
import { setupUser } from './test-utils/user';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Grid } from 'antd';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { renderWithProviders } from './test/renderWithProviders.tsx';

function mockBreakpoint(breakpoints: Partial<Record<string, boolean>>) {
  vi.spyOn(Grid, 'useBreakpoint').mockReturnValue(breakpoints as never);
}

function renderApp() {
  // SeriesList (y el resto de páginas con react-query) necesita QueryClient.
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  return renderWithProviders(
    <QueryClientProvider client={queryClient}>
      <App router={createMemoryAppRouter(['/admin'])} />
    </QueryClientProvider>,
  );
}

const user = setupUser();

describe('App router (sesión y navegación)', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('navegación SPA: con sesión (/api/admin/me → 200) renderiza el shell y navega a Series sin recarga', async () => {
    mockBreakpoint({ md: true });
    const fetchMock = vi.fn((input: RequestInfo) => {
      const url = String(input);
      if (url.includes('/api/admin/me')) {
        return Promise.resolve({
          ok: true,
          status: 200,
          json: () => Promise.resolve({ email: 'admin@ejemplo.com' }),
        } as Response);
      }
      // Series listing (y cualquier otro GET admin) devuelve lista vacía.
      return Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ items: [], total: 0, limit: 10, offset: 0 }),
      } as Response);
    });
    vi.stubGlobal('fetch', fetchMock);

    renderApp();

    // Shell rendered con email y control de usuario (logout dentro del dropdown).
    await screen.findByText('admin@ejemplo.com');
    expect(screen.getByRole('button', { name: /admin@ejemplo.com/i })).toBeInTheDocument();

    // La vista legacy Posts ya no existe en el menú (#117).
    expect(screen.queryByRole('menuitem', { name: /^posts$/i })).not.toBeInTheDocument();

    // Navegar a Series sin recarga - el Sider usa Menu antd con role="menuitem"
    await user.click(screen.getByRole('menuitem', { name: /series/i }));
    // Heading de Series (PageHeader) + acción principal.
    expect(await screen.findByRole('heading', { name: 'Series' })).toBeInTheDocument();
    await screen.findByRole('button', { name: /nueva serie/i });
  });

  it('sin sesión (/api/admin/me → 401) muestra Login y NO el shell', async () => {
    mockBreakpoint({ md: true });
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: false,
        status: 401,
        json: () => Promise.resolve({ error: 'unauthorized' }),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    renderApp();

    // Muestra Login, no el layout admin
    await screen.findByRole('button', {
      name: /iniciar sesión con pocket id/i,
    });
    expect(screen.queryByText('admin@ejemplo.com')).not.toBeInTheDocument();
    // Sin sesión → NO aparece el control de usuario ni Cerrar sesión
    expect(screen.queryByRole('button', { name: /admin@ejemplo.com/i })).not.toBeInTheDocument();
  });

  it('401 durante uso vuelve a Login', async () => {
    mockBreakpoint({ md: true });
    const fetchMock = vi.fn()
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ email: 'admin@ejemplo.com' }),
      } as Response)
      // llamadas posteriores a cualquier /api/admin/... devuelven 401
      .mockImplementation(() =>
        Promise.resolve({
          ok: false,
          status: 401,
          json: () => Promise.resolve({ error: 'unauthorized' }),
        } as Response),
      );
    vi.stubGlobal('fetch', fetchMock);

    renderApp();

    // Esperar a que cargue con sesión
    await screen.findByText('admin@ejemplo.com');

    // Importar apiGet y lanzar 401 durante uso (sesión expirada)
    // Esto dispara el unauthorizedHandler que limpia el usuario en AuthContext
    const { apiGet } = await import('./api/client');

    await act(async () => {
      await apiGet('/api/admin/me').catch(() => {});
    });

    // Tras el 401 handler, la sesión se borra y se muestra Login
    await screen.findByRole('button', { name: /iniciar sesión con pocket id/i });
    expect(screen.queryByText('admin@ejemplo.com')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /cerrar sesión/i })).not.toBeInTheDocument();
  });
});