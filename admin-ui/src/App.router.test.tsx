import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import App from './App.tsx';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Grid } from 'antd';
import type { ReactNode } from 'react';

function mockBreakpoint(breakpoints: Partial<Record<string, boolean>>) {
  vi.spyOn(Grid, 'useBreakpoint').mockReturnValue(breakpoints as never);
}

function renderWithRouter(ui: ReactNode) {
  return render(
    <MemoryRouter initialEntries={['/admin']}>
      {ui}
    </MemoryRouter>,
  );
}

const user = userEvent.setup();

describe('App router (sesión y navegación)', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('navegación SPA: con sesión (/api/admin/me → 200) renderiza el shell y navega a Posts sin recarga', async () => {
    mockBreakpoint({ md: true });
    const fetchMock = vi.fn(() =>
      Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ email: 'admin@ejemplo.com' }),
      } as Response),
    );
    vi.stubGlobal('fetch', fetchMock);

    renderWithRouter(<App />);

    // Shell rendered con email y logout
    await screen.findByText('admin@ejemplo.com');
    expect(screen.getByRole('button', { name: /cerrar sesión/i })).toBeInTheDocument();

    // Navegar a Posts sin recarga - el Sider usa Menu antd con role="menuitem"
    await user.click(screen.getByRole('menuitem', { name: /posts/i }));
    await screen.findByRole('heading', { name: 'Posts' });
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

    renderWithRouter(<App />);

    // Muestra Login, no el layout admin
    await screen.findByRole('button', {
      name: /iniciar sesión con pocket id/i,
    });
    expect(screen.queryByText('admin@ejemplo.com')).not.toBeInTheDocument();
    // Sin sesión → NO aparece el botón Cerrar sesión
    expect(screen.queryByRole('button', { name: /cerrar sesión/i })).not.toBeInTheDocument();
  });

  it('401 durante uso vuelve a Login', async () => {
    mockBreakpoint({ md: true });
    const fetchMock = vi.fn()
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ email: 'admin@ejemplo.com' }),
      } as Response)
      .mockResolvedValueOnce({
        ok: false,
        status: 401,
        json: () => Promise.resolve({ error: 'unauthorized' }),
      } as Response);
    vi.stubGlobal('fetch', fetchMock);

    renderWithRouter(<App />);

    // Esperar a que cargue con sesión
    await screen.findByText('admin@ejemplo.com');

    // Simular 401 durante uso (ej. sesión expirada)
    await user.click(screen.getByRole('menuitem', { name: /posts/i }));

    // Verificamos que vuelve a mostrar Login y NO el shell
    await screen.findByRole('button', { name: /iniciar sesión con pocket id/i });
    expect(screen.queryByText('admin@ejemplo.com')).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /cerrar sesión/i })).not.toBeInTheDocument();

  });
});