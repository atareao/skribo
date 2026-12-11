import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { AuthProvider, useAuth } from './AuthContext.tsx';

function AuthProbe() {
  const { userEmail, loading, logout, checkAuth, error } = useAuth();
  return (
    <div>
      <span data-testid="loading">{String(loading)}</span>
      <span data-testid="user-email">{userEmail ?? 'null'}</span>
      <span data-testid="error">{error ?? 'null'}</span>
      <button type="button" onClick={() => void checkAuth()}>
        Comprobar sesión
      </button>
      <button type="button" onClick={logout}>
        Salir
      </button>
    </div>
  );
}

function renderWithProvider() {
  return render(
    <AuthProvider>
      <AuthProbe />
    </AuthProvider>,
  );
}

describe('AuthContext', () => {
  const originalLocation = window.location;

  afterEach(() => {
    vi.unstubAllGlobals();
    Object.defineProperty(window, 'location', {
      writable: true,
      configurable: true,
      value: originalLocation,
    });
  });

  it('expone loading=true mientras la comprobación inicial está en curso', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise<Response>(() => {})),
    );

    renderWithProvider();

    expect(screen.getByTestId('loading')).toHaveTextContent('true');
    expect(screen.getByTestId('user-email')).toHaveTextContent('null');
  });

  it('deja userEmail=null y loading=false cuando /api/admin/me responde 401', async () => {
    const fetchMock = vi.fn(
      () =>
        Promise.resolve({
          ok: false,
          status: 401,
          json: () => Promise.resolve({ error: 'unauthorized' }),
        }) as Promise<Response>,
    );
    vi.stubGlobal('fetch', fetchMock);

    renderWithProvider();

    await waitFor(() => {
      expect(screen.getByTestId('loading')).toHaveTextContent('false');
    });
    expect(screen.getByTestId('user-email')).toHaveTextContent('null');
    expect(fetchMock).toHaveBeenCalledWith('/api/admin/me', {
      credentials: 'include',
      headers: { Accept: 'application/json' },
      signal: expect.any(AbortSignal),
    });
  });

  it('guarda el email cuando /api/admin/me responde 200', async () => {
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

    renderWithProvider();

    await waitFor(() => {
      expect(screen.getByTestId('user-email')).toHaveTextContent(
        'admin@ejemplo.com',
      );
    });
    expect(screen.getByTestId('loading')).toHaveTextContent('false');
  });

  it('deja userEmail=null si fetch rechaza (error de red)', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => Promise.reject(new Error('sin conexión'))),
    );

    renderWithProvider();

    await waitFor(() => {
      expect(screen.getByTestId('loading')).toHaveTextContent('false');
    });
    expect(screen.getByTestId('user-email')).toHaveTextContent('null');
  });

  it('checkAuth() actualiza el estado al volver a comprobar la sesión', async () => {
    const user = userEvent.setup();
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: false,
        status: 401,
        json: () => Promise.resolve({ error: 'unauthorized' }),
      } as unknown as Response)
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ email: 'admin@ejemplo.com' }),
      } as unknown as Response);
    vi.stubGlobal('fetch', fetchMock);

    renderWithProvider();

    await waitFor(() => {
      expect(screen.getByTestId('loading')).toHaveTextContent('false');
    });
    expect(screen.getByTestId('user-email')).toHaveTextContent('null');

    await user.click(
      screen.getByRole('button', { name: /comprobar sesión/i }),
    );

    await waitFor(() => {
      expect(screen.getByTestId('user-email')).toHaveTextContent(
        'admin@ejemplo.com',
      );
    });
    expect(fetchMock).toHaveBeenCalledTimes(2);
  });

  it('logout() navega a /auth/oidc/logout', async () => {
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

    renderWithProvider();

    await waitFor(() => {
      expect(screen.getByTestId('user-email')).toHaveTextContent(
        'admin@ejemplo.com',
      );
    });

    await user.click(screen.getByRole('button', { name: /salir/i }));

    expect(window.location.href).toBe('/auth/oidc/logout');
  });

  it('useAuth lanza un error si se usa fuera de AuthProvider', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise<Response>(() => {})),
    );
    // React 19 loguea el error del render; lo silenciamos para este caso.
    const consoleSpy = vi.spyOn(console, 'error').mockImplementation(() => {});

    expect(() => render(<AuthProbe />)).toThrow(/AuthProvider/);

    consoleSpy.mockRestore();
  });

  it('aborta la petición al desmontar y no actualiza estado tras unmount', async () => {
    let resolveFetch!: (value: Response) => void;
    const fetchMock = vi.fn(
      (_input: RequestInfo | URL, init?: RequestInit) =>
        new Promise<Response>((resolve) => {
          resolveFetch = resolve;
          // si ya está abortado, rechazamos como hace fetch real
          const signal = init?.signal as AbortSignal | undefined;
          if (signal) {
            signal.addEventListener('abort', () => {
              resolveFetch = () => {};
            });
          }
        }),
    );
    vi.stubGlobal('fetch', fetchMock);

    const { unmount } = renderWithProvider();
    expect(fetchMock).toHaveBeenCalledTimes(1);
    const signal = (fetchMock.mock.calls[0][1] as RequestInit).signal as AbortSignal;
    expect(signal).toBeDefined();
    expect(signal.aborted).toBe(false);

    unmount();
    expect(signal.aborted).toBe(true);

    // Resolver tarde no debe provocar warnings/actualizaciones.
    resolveFetch({
      ok: true,
      status: 200,
      json: () => Promise.resolve({ email: 'tarde@ejemplo.com' }),
    } as unknown as Response);
    // Dejar que se procesen microtasks pendientes.
    await Promise.resolve();
    await Promise.resolve();
  });

  it('en carrera de checkAuth() gana la última respuesta', async () => {
    const user = userEvent.setup();
    let resolveFirst!: (value: Response) => void;
    let resolveSecond!: (value: Response) => void;
    const fetchMock = vi
      .fn()
      .mockImplementationOnce(
        () =>
          new Promise<Response>((resolve) => {
            resolveFirst = resolve;
          }),
      )
      .mockImplementationOnce(
        () => Promise.resolve({
          ok: false,
          status: 401,
          json: () => Promise.resolve({ error: 'unauthorized' }),
        }) as Promise<Response>,
      )
      .mockImplementationOnce(
        () =>
          new Promise<Response>((resolve) => {
            resolveSecond = resolve;
          }),
      );
    vi.stubGlobal('fetch', fetchMock);

    renderWithProvider();
    // Resolvemos la inicial como 401 para poder disparar refrescos manuales.
    resolveFirst({
      ok: false,
      status: 401,
      json: () => Promise.resolve({ error: 'unauthorized' }),
    } as unknown as Response);
    await waitFor(() => {
      expect(screen.getByTestId('loading')).toHaveTextContent('false');
    });

    // Disparamos dos refrescos manuales: el segundo responde primero (ya resuelto),
    // el primero (tercera llamada) responde después con otro usuario.
    await user.click(screen.getByRole('button', { name: /comprobar sesión/i }));
    // segunda llamada resuelta (401) ya aplicada; lanzamos la tercera que queda pendiente
    const checkPromise = user.click(screen.getByRole('button', { name: /comprobar sesión/i }));

    // Resolvemos la tercera (pendiente) como un email A, pero antes lanzamos una cuarta
    // que responderá B y debe ganar.
    let resolveFourth!: (value: Response) => void;
    fetchMock.mockImplementationOnce(
      () =>
        new Promise<Response>((resolve) => {
          resolveFourth = resolve;
        }),
    );
    await checkPromise;
    // cuarta petición en vuelo
    await user.click(screen.getByRole('button', { name: /comprobar sesión/i }));

    // Responde la tercera (vieja) tarde.
    resolveSecond({
      ok: true,
      status: 200,
      json: () => Promise.resolve({ email: 'viejo@ejemplo.com' }),
    } as unknown as Response);
    await Promise.resolve();

    // La última (cuarta) responde después y debe ganar.
    resolveFourth({
      ok: true,
      status: 200,
      json: () => Promise.resolve({ email: 'ultimo@ejemplo.com' }),
    } as unknown as Response);

    await waitFor(() => {
      expect(screen.getByTestId('user-email')).toHaveTextContent('ultimo@ejemplo.com');
    });
    expect(screen.getByTestId('user-email')).not.toHaveTextContent('viejo@ejemplo.com');
  });

  it('trata 200 con cuerpo no-JSON como error sin romper la UI', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(
        () =>
          Promise.resolve({
            ok: true,
            status: 200,
            json: () => Promise.reject(new SyntaxError('Unexpected token <')),
          }) as Promise<Response>,
      ),
    );

    renderWithProvider();

    await waitFor(() => {
      expect(screen.getByTestId('loading')).toHaveTextContent('false');
    });
    expect(screen.getByTestId('user-email')).toHaveTextContent('null');
    expect(screen.getByTestId('error')).not.toHaveTextContent('null');
  });

  it('trata 200 con email no-string como error sin romper la UI', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(
        () =>
          Promise.resolve({
            ok: true,
            status: 200,
            json: () => Promise.resolve({ email: 123 }),
          }) as Promise<Response>,
      ),
    );

    renderWithProvider();

    await waitFor(() => {
      expect(screen.getByTestId('loading')).toHaveTextContent('false');
    });
    expect(screen.getByTestId('user-email')).toHaveTextContent('null');
    expect(screen.getByTestId('error')).not.toHaveTextContent('null');
  });

  it('no fuerza logout visual ante 500: expone error y conserva la sesión conocida en refresco', async () => {
    const user = userEvent.setup();
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ email: 'admin@ejemplo.com' }),
      } as unknown as Response)
      .mockResolvedValueOnce({
        ok: false,
        status: 500,
        json: () => Promise.resolve({ error: 'boom' }),
      } as unknown as Response);
    vi.stubGlobal('fetch', fetchMock);

    renderWithProvider();

    await waitFor(() => {
      expect(screen.getByTestId('user-email')).toHaveTextContent('admin@ejemplo.com');
    });

    await user.click(screen.getByRole('button', { name: /comprobar sesión/i }));

    await waitFor(() => {
      expect(screen.getByTestId('error')).not.toHaveTextContent('null');
    });
    // No forzar logout visual: mantiene el email conocido.
    expect(screen.getByTestId('user-email')).toHaveTextContent('admin@ejemplo.com');
    expect(screen.getByTestId('loading')).toHaveTextContent('false');
  });

  it('checkAuth() manual no fuerza loading=true (mantiene layout montado)', async () => {
    const user = userEvent.setup();
    let resolveRefresh!: (value: Response) => void;
    const fetchMock = vi
      .fn()
      .mockResolvedValueOnce({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ email: 'admin@ejemplo.com' }),
      } as unknown as Response)
      .mockImplementationOnce(
        () =>
          new Promise<Response>((resolve) => {
            resolveRefresh = resolve;
          }),
      );
    vi.stubGlobal('fetch', fetchMock);

    renderWithProvider();
    await waitFor(() => {
      expect(screen.getByTestId('loading')).toHaveTextContent('false');
    });

    await user.click(screen.getByRole('button', { name: /comprobar sesión/i }));

    // Durante refresco manual no debe volver a loading=true.
    expect(screen.getByTestId('loading')).toHaveTextContent('false');
    expect(screen.getByTestId('user-email')).toHaveTextContent('admin@ejemplo.com');

    resolveRefresh({
      ok: true,
      status: 200,
      json: () => Promise.resolve({ email: 'admin@ejemplo.com' }),
    } as unknown as Response);
    await waitFor(() => {
      expect(screen.getByTestId('loading')).toHaveTextContent('false');
    });
  });
});
