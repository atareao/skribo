import { describe, it, expect, vi, afterEach } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import Settings from './Settings.tsx';
import { MASKED_SECRET, type SettingsResponse } from '../types/content';

function jsonResponse(status: number, body: unknown) {
  return {
    ok: status >= 200 && status < 300,
    status,
    json: async () => body,
    text: async () => JSON.stringify(body),
  } as Response;
}

const fixture: SettingsResponse = {
  categories: {
    general: [
      {
        key: 'general.site_title',
        value: 'Mi blog',
        is_secret: false,
        category: 'general',
        description: 'Título del sitio',
      },
      {
        key: 'general.posts_per_page',
        value: '10',
        is_secret: false,
        category: 'general',
      },
      {
        key: 'general.comments_enabled',
        value: 'true',
        is_secret: false,
        category: 'general',
      },
    ],
    auth: [
      {
        key: 'auth.session_secret',
        is_secret: true,
        category: 'auth',
        has_value: false,
      },
    ],
    mail: [
      {
        key: 'mail.enabled',
        value: 'false',
        is_secret: false,
        category: 'mail',
      },
      {
        key: 'mail.api_url',
        value: 'https://apimail.example.com',
        is_secret: false,
        category: 'mail',
        description: 'URL de la API de apimail',
      },
      {
        key: 'mail.api_key',
        is_secret: true,
        category: 'mail',
        has_value: true,
        masked: MASKED_SECRET,
      },
      {
        key: 'mail.from_email',
        value: 'hola@example.com',
        is_secret: false,
        category: 'mail',
      },
      {
        key: 'mail.from_name',
        value: 'Mi blog',
        is_secret: false,
        category: 'mail',
      },
    ],
  },
};

function stubFetch(putStatus = 200, putBody: unknown = {}) {
  const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
    if (init?.method === 'PUT') {
      return jsonResponse(putStatus, putBody);
    }
    return jsonResponse(200, fixture);
  });
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

function putBody(fetchMock: ReturnType<typeof stubFetch>): Record<string, string> {
  const putCall = fetchMock.mock.calls.find((call) => call[1]?.method === 'PUT');
  expect(putCall).toBeDefined();
  return JSON.parse(putCall?.[1]?.body as string) as Record<string, string>;
}

describe('Settings: formulario por categorías', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('renderiza los ajustes agrupados por categoría con sus controles', async () => {
    stubFetch();
    render(<Settings />);

    // Encabezados de categoría
    expect(await screen.findByText('general')).toBeInTheDocument();
    expect(screen.getByText('mail')).toBeInTheDocument();

    // Texto con descripción
    expect(screen.getByLabelText(/general\.site_title/)).toHaveValue('Mi blog');
    expect(screen.getByText('Título del sitio')).toBeInTheDocument();
    expect(screen.getByLabelText(/mail\.api_url/)).toHaveValue(
      'https://apimail.example.com',
    );

    // Numérico conocido → InputNumber con el valor
    expect(screen.getByLabelText(/general\.posts_per_page/)).toHaveValue('10');

    // Booleanos → Switch (uno activado y otro desactivado)
    const sw = screen.getByRole('switch', { name: /general\.comments_enabled/ });
    expect(sw).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('switch', { name: /mail\.enabled/ })).toHaveAttribute(
      'aria-checked',
      'false',
    );
  });

  it('muestra los secretos enmascarados y nunca el valor real', async () => {
    stubFetch();
    render(<Settings />);

    const apiKey = await screen.findByLabelText(/mail\.api_key/);
    expect(apiKey).toHaveValue(MASKED_SECRET);
    expect(apiKey).toHaveAttribute('type', 'password');
    expect(MASKED_SECRET).toHaveLength(12);

    // Sin valor guardado: campo vacío, sin máscara previa
    const sessionSecret = screen.getByLabelText(/auth\.session_secret/);
    expect(sessionSecret).toHaveValue('');
  });

  it('al guardar sin tocar el secreto envía la máscara literal (el backend la ignora)', async () => {
    const user = userEvent.setup();
    const fetchMock = stubFetch();
    render(<Settings />);

    await screen.findByLabelText(/mail\.api_key/);
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText(/ajustes guardados/i)).toBeInTheDocument();
    const body = putBody(fetchMock);
    expect(body['mail.api_key']).toBe(MASKED_SECRET);
    expect(body['auth.session_secret']).toBe(MASKED_SECRET);
    // Las no secretas se envían con su valor actual
    expect(body['general.site_title']).toBe('Mi blog');
    expect(body['general.comments_enabled']).toBe('true');
    expect(body['mail.api_url']).toBe('https://apimail.example.com');
  });

  it('un secreto modificado envía el valor nuevo y los otros secretos no tocados siguen en máscara', async () => {
    const user = userEvent.setup();
    const fetchMock = stubFetch();
    render(<Settings />);

    const apiKey = await screen.findByLabelText(/mail\.api_key/);
    await user.clear(apiKey);
    await user.type(apiKey, 'nueva-clave');
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText(/ajustes guardados/i)).toBeInTheDocument();
    const body = putBody(fetchMock);
    expect(body['mail.api_key']).toBe('nueva-clave');
    // Otro secreto no tocado en la misma petición conserva la máscara literal.
    expect(body['auth.session_secret']).toBe(MASKED_SECRET);
  });

  it('muestra el error 400 del backend al guardar', async () => {
    const user = userEvent.setup();
    stubFetch(400, { error: 'URL de la API inválida' });
    render(<Settings />);

    await screen.findByLabelText(/mail\.api_url/);
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText('URL de la API inválida')).toBeInTheDocument();
  });

  it('mantiene los controles montados ante error de carga', async () => {
    const fetchMock = vi.fn(async () => jsonResponse(500, { error: 'boom' }));
    vi.stubGlobal('fetch', fetchMock);
    render(<Settings />);

    expect(await screen.findByText(/error interno del servidor/i)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /guardar/i })).toBeInTheDocument();
  });

  it('cambiar un Switch booleano y guardar envía el valor correcto como "true"/"false"', async () => {
    const user = userEvent.setup();
    const fetchMock = stubFetch();
    render(<Settings />);

    const sw = await screen.findByRole('switch', { name: /general\.comments_enabled/ });
    expect(sw).toHaveAttribute('aria-checked', 'true');
    await user.click(sw);
    expect(sw).toHaveAttribute('aria-checked', 'false');
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText(/ajustes guardados/i)).toBeInTheDocument();
    expect(putBody(fetchMock)['general.comments_enabled']).toBe('false');
  });

  it('deshabilita Guardar mientras la petición de guardado está en vuelo', async () => {
    const user = userEvent.setup();
    let resolvePut!: (r: Response) => void;
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'PUT') {
        return await new Promise<Response>((resolve) => {
          resolvePut = resolve;
        });
      }
      return jsonResponse(200, fixture);
    });
    vi.stubGlobal('fetch', fetchMock);
    render(<Settings />);

    await screen.findByLabelText(/mail\.api_url/);
    const save = screen.getByRole('button', { name: /guardar/i });
    expect(save).not.toBeDisabled();

    await user.click(save);
    const savingBtn = screen.getByRole('button', { name: /guardar/i });
    expect(savingBtn).toHaveClass('ant-btn-loading');

    resolvePut(jsonResponse(200, {}));
    expect(await screen.findByText(/ajustes guardados/i)).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /guardar/i })).not.toHaveClass('ant-btn-loading');
  });

  it('al borrar un secreto y guardar, el placeholder pasa a "Sin valor" (has_value resincronizado)', async () => {
    const user = userEvent.setup();
    stubFetch();
    render(<Settings />);

    const apiKey = await screen.findByLabelText(/mail\.api_key/);
    expect(apiKey).toHaveAttribute('placeholder', MASKED_SECRET);

    await user.clear(apiKey);
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText(/ajustes guardados/i)).toBeInTheDocument();

    // Tras guardar vacío, no debe quedar la máscara como placeholder obsoleto.
    expect(screen.getByLabelText(/mail\.api_key/)).toHaveValue('');
    expect(screen.getByLabelText(/mail\.api_key/)).toHaveAttribute(
      'placeholder',
      'Sin valor',
    );
  });
});

function stubTestFetch(postStatus: number, postBody: unknown) {
  const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
    if (init?.method === 'POST') {
      return jsonResponse(postStatus, postBody);
    }
    return jsonResponse(200, fixture);
  });
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

function postCall(fetchMock: ReturnType<typeof stubTestFetch>) {
  const call = fetchMock.mock.calls.find((c) => c[1]?.method === 'POST');
  expect(call).toBeDefined();
  return call!;
}

describe('Settings: botones Probar de integración', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('Probar mail hace POST a /test/mail con {api_url, api_key} actuales del form (sin guardar) y muestra el error del backend', async () => {
    const user = userEvent.setup();
    const fetchMock = stubTestFetch(200, {
      ok: false,
      error: 'Validación de formato OK, pero llamada real no implementada (TODO)',
    });
    render(<Settings />);

    const apiUrl = await screen.findByLabelText(/mail\.api_url/);
    await user.clear(apiUrl);
    await user.type(apiUrl, 'https://nuevo.example.com');

    // Solo mail es categoría de integración en el fixture: un único botón Probar
    expect(screen.getAllByRole('button', { name: /probar/i })).toHaveLength(1);
    await user.click(screen.getByRole('button', { name: /probar mail/i }));

    expect(
      await screen.findByText(/llamada real no implementada/i),
    ).toBeInTheDocument();

    const [url, init] = postCall(fetchMock);
    expect(url).toBe('/api/admin/settings/test/mail');
    const body = JSON.parse(init?.body as string) as Record<string, unknown>;
    expect(Object.keys(body).sort()).toEqual(['api_key', 'api_url']);
    expect(body.api_url).toBe('https://nuevo.example.com');
    // Secreto no tocado: se envía la máscara tal cual está en el form
    expect(body.api_key).toBe(MASKED_SECRET);
    // No se ha guardado nada (sin PUT)
    expect(fetchMock.mock.calls.some((c) => c[1]?.method === 'PUT')).toBe(false);
  });

  it('muestra mensaje de éxito cuando la prueba devuelve ok:true', async () => {
    const user = userEvent.setup();
    stubTestFetch(200, { ok: true });
    render(<Settings />);

    await screen.findByLabelText(/mail\.api_url/);
    await user.click(screen.getByRole('button', { name: /probar mail/i }));

    expect(await screen.findByText(/conexión correcta/i)).toBeInTheDocument();
  });

  it('parsea el cuerpo {error} cuando el POST de prueba responde 400', async () => {
    const user = userEvent.setup();
    stubTestFetch(400, { error: 'Credenciales inválidas o incompletas' });
    render(<Settings />);

    await screen.findByLabelText(/mail\.api_url/);
    await user.click(screen.getByRole('button', { name: /probar mail/i }));

    expect(
      await screen.findByText('Credenciales inválidas o incompletas'),
    ).toBeInTheDocument();
  });
});
