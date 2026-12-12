import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import Login from './Login.tsx';

describe('Login', () => {
  const originalLocation = window.location;

  afterEach(() => {
    vi.unstubAllGlobals();
    Object.defineProperty(window, 'location', {
      writable: true,
      configurable: true,
      value: originalLocation,
    });
  });

  it('renderiza el botón de acceso con Pocket ID', () => {
    render(<Login />);

    expect(
      screen.getByRole('button', { name: /iniciar sesión con pocket id/i }),
    ).toBeInTheDocument();
  });

  it('redirige el navegador a /auth/oidc/login al pulsar el botón', async () => {
    const user = userEvent.setup();

    Object.defineProperty(window, 'location', {
      writable: true,
      configurable: true,
      value: { ...originalLocation, href: '' },
    });

    render(<Login />);

    await user.click(
      screen.getByRole('button', { name: /iniciar sesión con pocket id/i }),
    );

    expect(window.location.href).toBe('/auth/oidc/login');
  });
});
