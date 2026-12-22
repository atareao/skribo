import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import Redirects from './Redirects';
import type { Redirect } from '../types/redirects';

function makeRedirect(overrides: Partial<Redirect> = {}): Redirect {
  return {
    id: '1',
    from_path: '/viejo',
    to_path: '/nuevo',
    status_code: 301,
    created_at: '2026-12-12T10:00:00Z',
    updated_at: '2026-12-12T10:00:00Z',
    hits: 0,
    ...overrides,
  };
}

function jsonResponse(body: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    json: async () => body,
    text: async () => JSON.stringify(body),
  } as Response;
}

function listResponse(items: Redirect[], total = items.length) {
  return { items, total, limit: 10, offset: 0 };
}

type Call = { url: string; method: string; body: unknown };

function setupFetch(handlers: {
  onGet?: (call: Call, n: number) => Response | Promise<Response>;
  onPost?: (call: Call) => Response | Promise<Response>;
  onPut?: (call: Call) => Response | Promise<Response>;
  onDelete?: (call: Call) => Response | Promise<Response>;
}) {
  const calls: Call[] = [];
  let getCount = 0;
  const fetchMock = vi.fn(async (input: RequestInfo, init?: RequestInit) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    let body: unknown = null;
    if (typeof init?.body === 'string') {
      try {
        body = JSON.parse(init.body) as unknown;
      } catch {
        body = init.body;
      }
    }
    const call: Call = { url, method, body };
    calls.push(call);
    if (method === 'GET') {
      getCount += 1;
      return handlers.onGet
        ? handlers.onGet(call, getCount)
        : jsonResponse(listResponse([makeRedirect()]));
    }
    if (method === 'POST') {
      return handlers.onPost ? handlers.onPost(call) : jsonResponse(makeRedirect(), 201);
    }
    if (method === 'PUT') {
      return handlers.onPut ? handlers.onPut(call) : jsonResponse(makeRedirect());
    }
    if (method === 'DELETE') {
      return handlers.onDelete ? handlers.onDelete(call) : jsonResponse({ ok: true });
    }
    return jsonResponse({}, 405);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('Redirects: gestión de redirecciones', () => {
  it('renderiza la tabla paginada con mock GET y las columnas esperadas', async () => {
    const { calls } = setupFetch({
      onGet: () =>
        jsonResponse(
          listResponse(
            [
              makeRedirect(),
              makeRedirect({
                id: '2',
                from_path: '/antiguo',
                to_path: '/destino/',
                status_code: 302,
                created_at: '2026-12-11T09:30:00Z',
              }),
            ],
            2,
          ),
        ),
    });

    render(<Redirects />);

    expect(await screen.findByText('/viejo')).toBeInTheDocument();
    expect(screen.getByText('/nuevo')).toBeInTheDocument();
    expect(screen.getByText('/antiguo')).toBeInTheDocument();
    expect(screen.getByText('/destino/')).toBeInTheDocument();

    for (const header of ['Origen', 'Destino', 'Código', 'Creado', 'Acciones']) {
      expect(screen.getByRole('columnheader', { name: header })).toBeInTheDocument();
    }
    expect(screen.getByText('301')).toBeInTheDocument();
    expect(screen.getByText('302')).toBeInTheDocument();
    expect(screen.getByText('2026-12-12T10:00:00Z')).toBeInTheDocument();

    expect(screen.getByRole('button', { name: 'Nueva redirección' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Editar /viejo' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Borrar /viejo' })).toBeInTheDocument();

    const getCall = calls[0];
    expect(getCall?.url).toContain('/api/admin/redirects?');
    expect(getCall?.url).toContain('limit=10');
    expect(getCall?.url).toContain('offset=0');
    expect(getCall?.method).toBe('GET');
  });

  it('crea una redirección con POST y refresca la lista', async () => {
    const user = userEvent.setup();
    const created = makeRedirect({ id: '9', from_path: '/a', to_path: '/b', status_code: 301 });
    const { calls } = setupFetch({
      onGet: (_call, n) =>
        jsonResponse(listResponse(n === 1 ? [makeRedirect()] : [makeRedirect(), created], n === 1 ? 1 : 2)),
      onPost: () => jsonResponse(created, 201),
    });

    render(<Redirects />);
    expect(await screen.findByText('/viejo')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Nueva redirección' }));

    const fromInput = await screen.findByLabelText('Origen');
    const toInput = screen.getByLabelText('Destino');
    await user.type(fromInput, '/a');
    await user.type(toInput, '/b');

    await user.click(screen.getByRole('button', { name: 'Crear' }));

    await waitFor(() => {
      const post = calls.find((c) => c.method === 'POST');
      expect(post).toBeDefined();
      expect(post?.url).toContain('/api/admin/redirects');
      expect(post?.body).toEqual({ from_path: '/a', to_path: '/b', status_code: 301 });
    });

    await waitFor(() => {
      expect(screen.queryByLabelText('Origen')).not.toBeInTheDocument();
    });
    expect(await screen.findByText('/a')).toBeInTheDocument();
    expect(calls.filter((c) => c.method === 'GET').length).toBeGreaterThan(1);
  });

  it('edita una redirección con PUT precargando los valores de la fila', async () => {
    const user = userEvent.setup();
    const updated = makeRedirect({ to_path: '/nuevo-destino', status_code: 301 });
    const { calls } = setupFetch({
      onGet: (_call, n) =>
        jsonResponse(listResponse([n === 1 ? makeRedirect() : updated])),
      onPut: () => jsonResponse(updated),
    });

    render(<Redirects />);
    await user.click(await screen.findByRole('button', { name: 'Editar /viejo' }));

    const toInput = await screen.findByLabelText('Destino');
    expect(toInput).toHaveValue('/nuevo');
    expect(screen.getByLabelText('Origen')).toHaveValue('/viejo');

    await user.clear(toInput);
    await user.type(toInput, '/nuevo-destino');
    await user.click(screen.getByRole('button', { name: 'Guardar' }));

    await waitFor(() => {
      const put = calls.find((c) => c.method === 'PUT');
      expect(put).toBeDefined();
      expect(put?.url).toContain('/api/admin/redirects/1');
      expect(put?.body).toEqual({ from_path: '/viejo', to_path: '/nuevo-destino', status_code: 301 });
    });

    await waitFor(() => {
      expect(screen.queryByLabelText('Origen')).not.toBeInTheDocument();
    });
    expect(await screen.findByText('/nuevo-destino')).toBeInTheDocument();
  });

  it('elimina una redirección con DELETE tras confirmar y refresca la lista', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({
      onGet: (_call, n) => jsonResponse(listResponse(n === 1 ? [makeRedirect()] : [], n === 1 ? 1 : 0)),
      onDelete: () => jsonResponse({ ok: true }),
    });

    render(<Redirects />);
    await user.click(await screen.findByRole('button', { name: 'Borrar /viejo' }));

    expect(await screen.findByText(/Borrar esta redirecci/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Borrar' }));

    await waitFor(() => {
      const del = calls.find((c) => c.method === 'DELETE');
      expect(del).toBeDefined();
      expect(del?.url).toContain('/api/admin/redirects/1');
    });

    expect(await screen.findByText('No hay redirecciones que mostrar')).toBeInTheDocument();
  });

  it('muestra el error 400 del backend dentro del modal al crear', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({
      onPost: () => jsonResponse({ error: 'from_path debe empezar por / y no ser vacío' }, 400),
    });

    render(<Redirects />);
    expect(await screen.findByText('/viejo')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Nueva redirección' }));
    await user.type(await screen.findByLabelText('Origen'), '/x');
    await user.type(screen.getByLabelText('Destino'), '/y');
    await user.click(screen.getByRole('button', { name: 'Crear' }));

    expect(await screen.findByText('from_path debe empezar por / y no ser vacío')).toBeInTheDocument();
    // El modal permanece abierto para corregir el error.
    expect(screen.getByLabelText('Origen')).toHaveValue('/x');
    expect(calls.some((c) => c.method === 'POST')).toBe(true);
  });

  it('valida en cliente que origen y destino empiecen por / antes de enviar', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({});

    render(<Redirects />);
    expect(await screen.findByText('/viejo')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Nueva redirección' }));
    await user.type(await screen.findByLabelText('Origen'), 'sin-barra');
    await user.type(screen.getByLabelText('Destino'), 'tampoco');
    await user.click(screen.getByRole('button', { name: 'Crear' }));

    const errors = await screen.findAllByText(/debe ser un path same-site \(p\. ej\. \/ruta-antigua\)/);
    expect(errors).toHaveLength(2);
    expect(await screen.findByText('El origen debe ser un path same-site (p. ej. /ruta-antigua)')).toBeInTheDocument();
    expect(await screen.findByText('El destino debe ser un path same-site (p. ej. /ruta-antigua)')).toBeInTheDocument();

    const fromInput = screen.getByLabelText('Origen');
    expect(fromInput).toHaveAttribute('aria-invalid', 'true');
    expect(fromInput).toHaveAttribute('aria-describedby', 'redirect-from-error');
    expect(document.getElementById('redirect-from-error')).not.toBeNull();
    const toInput = screen.getByLabelText('Destino');
    expect(toInput).toHaveAttribute('aria-invalid', 'true');
    expect(toInput).toHaveAttribute('aria-describedby', 'redirect-to-error');
    expect(document.getElementById('redirect-to-error')).not.toBeNull();

    expect(calls.some((c) => c.method === 'POST')).toBe(false);
  });

  it('valida en cliente campos vacíos antes de enviar', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({});

    render(<Redirects />);
    expect(await screen.findByText('/viejo')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Nueva redirección' }));
    expect(await screen.findByLabelText('Origen')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Crear' }));

    expect(await screen.findByText('El origen es obligatorio y debe empezar por /')).toBeInTheDocument();
    expect(await screen.findByText('El destino es obligatorio y debe empezar por /')).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'POST')).toBe(false);
  });

  it('rechaza paths no same-site (//externo.com) y %2f codificado en cliente', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({});

    render(<Redirects />);
    expect(await screen.findByText('/viejo')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Nueva redirección' }));
    await user.type(await screen.findByLabelText('Origen'), '//externo.com');
    await user.type(screen.getByLabelText('Destino'), '/%2f%2fevil.com');
    await user.click(screen.getByRole('button', { name: 'Crear' }));

    expect(await screen.findByText('El origen debe ser un path same-site (p. ej. /ruta-antigua)')).toBeInTheDocument();
    expect(await screen.findByText('El destino debe ser un path same-site (p. ej. /ruta-antigua)')).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'POST')).toBe(false);
  });

  it('rechaza self-loop en cliente (origen y destino normalizados iguales)', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({});

    render(<Redirects />);
    expect(await screen.findByText('/viejo')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Nueva redirección' }));
    await user.type(await screen.findByLabelText('Origen'), '/MISMA/');
    await user.type(screen.getByLabelText('Destino'), '/misma');
    await user.click(screen.getByRole('button', { name: 'Crear' }));

    expect(
      await screen.findByText('El destino no puede resolver al mismo path que el origen'),
    ).toBeInTheDocument();
    expect(calls.some((c) => c.method === 'POST')).toBe(false);
  });

  it('muestra el error 409 en el modal al crear un from_path duplicado', async () => {
    const user = userEvent.setup();
    setupFetch({
      onPost: () => jsonResponse({ error: 'from_path ya existe' }, 409),
    });

    render(<Redirects />);
    expect(await screen.findByText('/viejo')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Nueva redirección' }));
    await user.type(await screen.findByLabelText('Origen'), '/viejo');
    await user.type(screen.getByLabelText('Destino'), '/otro');
    await user.click(screen.getByRole('button', { name: 'Crear' }));

    expect(await screen.findByText('from_path ya existe')).toBeInTheDocument();
    expect(screen.getByLabelText('Origen')).toHaveValue('/viejo');
    expect(screen.getByLabelText('Destino')).toHaveValue('/otro');
  });

  it('muestra el error 409 en el modal al editar a un from_path duplicado', async () => {
    const user = userEvent.setup();
    setupFetch({
      onPut: () => jsonResponse({ error: 'from_path ya existe' }, 409),
    });

    render(<Redirects />);
    await user.click(await screen.findByRole('button', { name: 'Editar /viejo' }));

    const fromInput = await screen.findByLabelText('Origen');
    expect(fromInput).toHaveValue('/viejo');
    await user.clear(fromInput);
    await user.type(fromInput, '/duplicado');
    await user.click(screen.getByRole('button', { name: 'Guardar' }));

    expect(await screen.findByText('from_path ya existe')).toBeInTheDocument();
    expect(screen.getByLabelText('Origen')).toHaveValue('/duplicado');
  });

  it('pide el offset correcto al cambiar de página por interacción', async () => {
    const user = userEvent.setup();
    const page1 = makeRedirect({ id: 'p1', from_path: '/pagina-1' });
    const page2 = makeRedirect({ id: 'p2', from_path: '/pagina-2', to_path: '/destino-2' });
    const { calls } = setupFetch({
      onGet: (call) =>
        jsonResponse(
          call.url.includes('offset=10')
            ? { items: [page2], total: 25, limit: 10, offset: 10 }
            : { items: [page1], total: 25, limit: 10, offset: 0 },
        ),
    });

    render(<Redirects />);
    expect(await screen.findByText('/pagina-1')).toBeInTheDocument();

    const page2Btn = await screen.findByRole('listitem', { name: '2' });
    await user.click(within(page2Btn).getByText('2'));

    expect(await screen.findByText('/pagina-2')).toBeInTheDocument();
    const lastGet = [...calls].reverse().find((c) => c.method === 'GET');
    expect(lastGet?.url).toContain('/api/admin/redirects?');
    expect(lastGet?.url).toContain('limit=10');
    expect(lastGet?.url).toContain('offset=10');
  });
});
