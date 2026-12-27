import { screen, within } from '@testing-library/react';
import { setupUser } from '../test-utils/user';
import { MemoryRouter, Route, Routes } from 'react-router-dom';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { Grid } from 'antd';
import AdminLayout from './AdminLayout.tsx';
import { THEME_STORAGE_KEY } from '../theme/tokens.ts';
import { renderWithProviders } from '../test/renderWithProviders.tsx';

const { logout } = vi.hoisted(() => ({ logout: vi.fn() }));

vi.mock('../context/AuthContext.tsx', () => ({
  useAuth: () => ({
    userEmail: 'admin@ejemplo.com',
    loading: false,
    error: null,
    checkAuth: vi.fn(),
    logout,
  }),
}));

function mockBreakpoint(breakpoints: Partial<Record<string, boolean>>) {
  vi.spyOn(Grid, 'useBreakpoint').mockReturnValue(breakpoints as never);
}

function mockMatchMedia(prefersDark = false) {
  const mock = vi.fn().mockImplementation((query: string) => ({
    matches: prefersDark && query === '(prefers-color-scheme: dark)',
    media: query,
    onchange: null,
    addListener: vi.fn(),
    removeListener: vi.fn(),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    dispatchEvent: vi.fn(),
  }));
  Object.defineProperty(window, 'matchMedia', { writable: true, value: mock });
  vi.stubGlobal('matchMedia', mock);
}

function renderLayout(initialEntry = '/admin/series') {
  return renderWithProviders(
    <MemoryRouter initialEntries={[initialEntry]}>
      <Routes>
        <Route path="/admin" element={<AdminLayout />}>
          <Route index element={<div>Dashboard page</div>} />
          <Route path="series" element={<div>Series page</div>} />
          <Route path="media" element={<div>Media page</div>} />
          <Route path="settings" element={<div>Settings page</div>} />
        </Route>
      </Routes>
    </MemoryRouter>,
  );
}

describe('AdminLayout (shell sin barra superior)', () => {
  beforeEach(() => {
    logout.mockClear();
    window.localStorage.clear();
    mockMatchMedia(false);
    mockBreakpoint({ md: true });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('no renderiza la barra superior (header/banner) ni migas', () => {
    renderLayout();
    expect(screen.queryByRole('banner')).not.toBeInTheDocument();
    expect(screen.queryByRole('navigation', { name: /breadcrumb/i })).not.toBeInTheDocument();
  });

  it('muestra el wordmark Skribo y la versión en el sidebar', () => {
    renderLayout();
    expect(screen.getAllByText(/skribo/i).length).toBeGreaterThan(0);
    expect(screen.getByText(/^v\d+\.\d+\.\d+/)).toBeInTheDocument();
  });

  it('muestra el conmutador de tema en el sidebar y persiste la preferencia', async () => {
    const user = setupUser();
    renderLayout();
    // Sin preferencia guardada el modo inicial es oscuro.
    const toggle = screen.getByRole('button', { name: /cambiar a modo claro/i });
    await user.click(toggle);
    expect(window.localStorage.getItem(THEME_STORAGE_KEY)).toBe('light');
    expect(
      screen.getByRole('button', { name: /cambiar a modo oscuro/i }),
    ).toBeInTheDocument();
  });

  it('resalta la sección activa según la ruta', () => {
    renderLayout('/admin/series');
    const menuitem = screen.getByRole('menuitem', { name: /series/i });
    expect(menuitem.closest('li')).toHaveClass('ant-menu-item-selected');
  });

  it('el menú no incluye la vista legacy Posts (#117)', () => {
    renderLayout();
    expect(screen.queryByRole('menuitem', { name: /^posts$/i })).not.toBeInTheDocument();
  });

  it('dropdown de usuario muestra email y permite cerrar sesión', async () => {
    const user = setupUser();
    renderLayout();
    await user.click(screen.getByRole('button', { name: /admin@ejemplo.com/i }));
    expect(
      await screen.findByRole('menuitem', { name: /cerrar sesión/i }),
    ).toBeInTheDocument();
    await user.click(screen.getByRole('menuitem', { name: /cerrar sesión/i }));
    expect(logout).toHaveBeenCalled();
  });

  it('sidebar desktop es colapsable y oculta textos al colapsar', async () => {
    const user = setupUser();
    renderLayout();
    const collapseBtn = screen.getByRole('button', { name: /contraer menú lateral/i });
    expect(screen.getByText('admin@ejemplo.com')).toBeInTheDocument();
    expect(screen.getByText(/^v\d+\.\d+\.\d+/)).toBeInTheDocument();

    await user.click(collapseBtn);

    expect(
      screen.getByRole('button', { name: /expandir menú lateral/i }),
    ).toBeInTheDocument();
    // Al colapsar se ocultan email y versión (solo iconos).
    expect(screen.queryByText('admin@ejemplo.com')).not.toBeInTheDocument();
    expect(screen.queryByText(/^v\d+\.\d+\.\d+/)).not.toBeInTheDocument();
    // El menú sigue existiendo (iconos).
    expect(screen.getByRole('menuitem', { name: /series/i })).toBeInTheDocument();
  });

  it('en móvil muestra botón abrir menú, abre Drawer con controles y versión', async () => {
    const user = setupUser();
    mockBreakpoint({ md: false });
    renderLayout();
    const trigger = screen.getByRole('button', { name: /abrir menú/i });
    expect(trigger).toHaveAttribute('aria-label', 'Abrir menú');
    await user.click(trigger);

    const drawer = await screen.findByRole('dialog');
    expect(within(drawer).getByRole('menuitem', { name: /series/i })).toBeInTheDocument();
    // Controles dentro del drawer.
    expect(within(drawer).getByRole('button', { name: /cambiar a modo claro/i })).toBeInTheDocument();
    expect(within(drawer).getByRole('button', { name: /admin@ejemplo.com/i })).toBeInTheDocument();
    expect(within(drawer).getByText(/^v\d+\.\d+\.\d+/)).toBeInTheDocument();
    // Cerrar sesión accesible desde el dropdown de usuario dentro del drawer.
    await user.click(within(drawer).getByRole('button', { name: /admin@ejemplo.com/i }));
    expect(
      await screen.findByRole('menuitem', { name: /cerrar sesión/i }),
    ).toBeInTheDocument();
  });

  it('cerrar el Drawer al seleccionar una sección navega', async () => {
    const user = setupUser();
    mockBreakpoint({ md: false });
    renderLayout('/admin');
    await user.click(screen.getByRole('button', { name: /abrir menú/i }));
    await user.click(screen.getByRole('menuitem', { name: /series/i }));
    expect(await screen.findByText('Series page')).toBeInTheDocument();
  });
});
