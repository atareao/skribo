import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ThemeProvider, useTheme } from './ThemeContext.tsx';
import { THEME_STORAGE_KEY } from './tokens.ts';

function Probe() {
  const { mode, toggle } = useTheme();
  return (
    <div>
      <span data-testid="mode">{mode}</span>
      <button type="button" onClick={toggle}>
        alternar
      </button>
    </div>
  );
}

function mockMatchMedia(prefersDark: boolean) {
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

describe('ThemeContext', () => {
  beforeEach(() => {
    window.localStorage.clear();
    mockMatchMedia(false);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
    document.body.style.cssText = '';
  });

  it('sin preferencia guardada arranca en oscuro', () => {
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    expect(screen.getByTestId('mode')).toHaveTextContent('dark');
  });

  it('sin preferencia guardada arranca en oscuro aunque el sistema prefiera claro', () => {
    mockMatchMedia(false);
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    expect(screen.getByTestId('mode')).toHaveTextContent('dark');
  });

  it('alternar cambia el tema y persiste la preferencia', async () => {
    const user = userEvent.setup();
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    await user.click(screen.getByRole('button', { name: /alternar/i }));
    expect(screen.getByTestId('mode')).toHaveTextContent('light');
    expect(window.localStorage.getItem(THEME_STORAGE_KEY)).toBe('light');
    await user.click(screen.getByRole('button', { name: /alternar/i }));
    expect(screen.getByTestId('mode')).toHaveTextContent('dark');
    expect(window.localStorage.getItem(THEME_STORAGE_KEY)).toBe('dark');
  });

  it('restaura la preferencia guardada en claro', () => {
    window.localStorage.setItem(THEME_STORAGE_KEY, 'light');
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    expect(screen.getByTestId('mode')).toHaveTextContent('light');
  });

  it('restaura la preferencia guardada en oscuro', () => {
    window.localStorage.setItem(THEME_STORAGE_KEY, 'dark');
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    expect(screen.getByTestId('mode')).toHaveTextContent('dark');
  });

  it('pinta el fondo del body según el modo, sin margen por defecto', async () => {
    const user = userEvent.setup();
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    // Oscuro por defecto: fondo colorBgLayout oscuro, sin marco blanco.
    expect(document.body.style.margin).toBe('0px');
    expect(document.body.style.minHeight).toBe('100vh');
    expect(document.body.style.backgroundColor).toBe('rgb(0, 0, 0)');

    await user.click(screen.getByRole('button', { name: /alternar/i }));
    expect(document.body.style.backgroundColor).toBe('rgb(245, 245, 245)');
  });

  it('una preferencia inválida cae a oscuro sin romper', () => {
    window.localStorage.setItem(THEME_STORAGE_KEY, 'banana');
    render(
      <ThemeProvider>
        <Probe />
      </ThemeProvider>,
    );
    expect(screen.getByTestId('mode')).toHaveTextContent('dark');
  });
});
