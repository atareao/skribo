import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { MockedFunction } from 'vitest';
import SetupWizard from './SetupWizard.tsx';

// Mock solo de message.error usando vi.hoisted
const { messageErrorMock } = vi.hoisted(() => ({
  messageErrorMock: vi.fn(),
}));

vi.mock('antd', async (importOriginal) => {
  const actual = await importOriginal<typeof import('antd')>();
  return {
    ...actual,
    message: {
      ...actual.message,
      error: messageErrorMock,
    },
  };
});

describe('SetupWizard', () => {
  const originalLocation = window.location;

  afterEach(() => {
    vi.unstubAllGlobals();
    Object.defineProperty(window, 'location', {
      writable: true,
      configurable: true,
      value: originalLocation,
    });
    messageErrorMock.mockClear();
  });

  it('renderiza los 7 campos del formulario', () => {
    render(<SetupWizard />);

    expect(screen.getByLabelText(/URL del sitio/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Título del sitio/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Nombre del autor/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Issuer OIDC/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Client ID OIDC/i)).toBeInTheDocument();
    expect(screen.getByLabelText(/Client Secret OIDC/i)).toBeInTheDocument();
    expect(
      screen.getByLabelText(/Email del administrador/i),
    ).toBeInTheDocument();
    expect(
      screen.getByRole('button', { name: /guardar configuración/i }),
    ).toBeInTheDocument();
  });

  it('no llama a fetch al enviar con campos vacíos', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(
      () =>
        Promise.resolve({
          ok: true,
          json: () =>
            Promise.resolve({ ok: true, redirect: '/auth/oidc/login' }),
        }) as Promise<Response>,
    );
    vi.stubGlobal('fetch', fetchMock);

    render(<SetupWizard />);

    await user.click(
      screen.getByRole('button', { name: /guardar configuración/i }),
    );

    expect(
      await screen.findByText('La URL del sitio es obligatoria'),
    ).toBeInTheDocument();
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it('llama a fetch con redirect: manual y navega en éxito (302/opaqueredirect)', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(
      () =>
        Promise.resolve({
          type: 'opaqueredirect',
          status: 0,
        }) as Promise<Response>,
    );
    vi.stubGlobal('fetch', fetchMock);

    // Evitar navegación real en jsdom
    const originalLocation = window.location;
    Object.defineProperty(window, 'location', {
      writable: true,
      configurable: true,
      value: { ...originalLocation, href: '' },
    });

    render(<SetupWizard />);

    // Rellenar todos los campos requeridos
    const fill = async (label: string, value: string) => {
      const input = screen.getByLabelText(new RegExp(label, 'i'));
      await user.type(input, value);
    };

    await fill('URL del sitio', 'https://ejemplo.com');
    await fill('Título del sitio', 'Mi sitio');
    await fill('Nombre del autor', 'Autor Test');
    await fill('Issuer OIDC', 'https://idp.ejemplo.com');
    await fill('Client ID OIDC', 'client-id');
    await fill('Client Secret OIDC', 'client-secret');
    await fill('Email del administrador', 'admin@ejemplo.com');

    await user.click(
      screen.getByRole('button', { name: /guardar configuración/i }),
    );

    expect(fetchMock).toHaveBeenCalledTimes(1);
    const call = (fetchMock as MockedFunction<typeof fetch>).mock.calls[0];
    expect(call[0]).toBe('/admin/setup');
    expect(call[1]).toMatchObject({ method: 'POST', redirect: 'manual' });
    await waitFor(() => {
      expect(window.location.href).toBe('/auth/oidc/login');
    });
  });

  it('muestra error cuando el backend responde 400 con { error }', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(
      () =>
        Promise.resolve({
          ok: false,
          status: 400,
          json: () => Promise.resolve({ error: 'Configuración inválida' }),
        }) as Promise<Response>,
    );
    vi.stubGlobal('fetch', fetchMock);

    render(<SetupWizard />);

    // Rellenar todos los campos requeridos
    const fill = async (label: string, value: string) => {
      const input = screen.getByLabelText(new RegExp(label, 'i'));
      await user.type(input, value);
    };

    await fill('URL del sitio', 'https://ejemplo.com');
    await fill('Título del sitio', 'Mi sitio');
    await fill('Nombre del autor', 'Autor Test');
    await fill('Issuer OIDC', 'https://idp.ejemplo.com');
    await fill('Client ID OIDC', 'client-id');
    await fill('Client Secret OIDC', 'client-secret');
    await fill('Email del administrador', 'admin@ejemplo.com');

    await user.click(
      screen.getByRole('button', { name: /guardar configuración/i }),
    );

    expect(await screen.findByText('Configuración inválida')).toBeInTheDocument();
    expect(messageErrorMock).toHaveBeenCalledWith('Configuración inválida');
  });

  it('muestra la identidad de marca Skribo en teal', () => {
    render(<SetupWizard />);
    expect(screen.getByTestId('skribo-brand')).toBeInTheDocument();
    expect(screen.getByTestId('skribo-brand-mark')).toHaveStyle({
      backgroundColor: 'rgb(13, 148, 136)',
    });
  });
});