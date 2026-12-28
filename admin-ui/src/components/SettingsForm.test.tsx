import { afterEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor } from '@testing-library/react';
import { setupUser } from '../test-utils/user';
import { Grid } from 'antd';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { renderWithProviders } from '../test/renderWithProviders';
import { SettingsForm } from './SettingsForm.tsx';
import { MASKED_SECRET, type SettingsResponse } from '../types/content';

function jsonResponse(status: number, body: unknown): Response {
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
    seo: [
      {
        key: 'seo.robots_txt',
        value: 'User-agent: *\nDisallow: /admin/',
        is_secret: false,
        category: 'seo',
      },
    ],
    auth: [
      {
        key: 'auth.session_secret',
        is_secret: true,
        category: 'auth',
        has_value: false,
      },
      {
        key: 'auth.oidc_issuer',
        value: 'https://id.example.com',
        is_secret: false,
        category: 'auth',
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
    ],
    matrix: [
      {
        key: 'matrix.enabled',
        value: 'true',
        is_secret: false,
        category: 'matrix',
      },
      {
        key: 'matrix.homeserver',
        value: 'https://matrix.example.com',
        is_secret: false,
        category: 'matrix',
      },
      {
        key: 'matrix.room_id',
        value: '!sala:example.com',
        is_secret: false,
        category: 'matrix',
      },
      {
        key: 'matrix.access_token',
        is_secret: true,
        category: 'matrix',
        has_value: true,
        masked: MASKED_SECRET,
      },
    ],
    contact: [
      {
        key: 'contact_webhook_url',
        value: 'https://hook.example.com',
        is_secret: false,
        category: 'contact',
      },
    ],
    custom_cat: [
      {
        key: 'custom_cat.foo',
        value: 'bar',
        is_secret: false,
        category: 'custom_cat',
      },
    ],
  },
};

type FetchCall = { url: string; method: string; body: unknown };

function makeFetch(
  opts: {
    getResponse?: () => Response;
    putResponse?: () => Response;
    postResponse?: () => Response;
  } = {},
) {
  const calls: FetchCall[] = [];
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
    calls.push({ url, method, body });

    if (method === 'PUT') {
      return opts.putResponse ? opts.putResponse() : jsonResponse(200, { ok: true });
    }
    if (method === 'POST') {
      return opts.postResponse ? opts.postResponse() : jsonResponse(200, { ok: true });
    }
    return opts.getResponse ? opts.getResponse() : jsonResponse(200, fixture);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}

function renderForm(props: { onSaved?: () => void } = {}) {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  const result = renderWithProviders(
    <QueryClientProvider client={queryClient}>
      <SettingsForm {...props} />
    </QueryClientProvider>,
  );
  return { ...result, queryClient };
}

function putBody(calls: FetchCall[]): Record<string, string> {
  const put = calls.find((c) => c.method === 'PUT');
  expect(put).toBeDefined();
  return put?.body as Record<string, string>;
}

async function openTab(user: ReturnType<typeof setupUser>, name: RegExp | string) {
  await user.click(await screen.findByRole('tab', { name }));
}

describe('SettingsForm: carga, error y estados vacíos', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('muestra un Skeleton mientras carga los ajustes', () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(() => new Promise<Response>(() => {})),
    );
    renderForm();

    expect(screen.getByRole('status', { name: /cargando configuración/i })).toBeInTheDocument();
    expect(document.querySelector('.ant-skeleton')).toBeTruthy();
  });

  it('muestra un Alert de error si falla la carga', async () => {
    makeFetch({ getResponse: () => jsonResponse(500, { error: 'boom' }) });
    renderForm();

    expect(await screen.findByText('No se pudo cargar la configuración')).toBeInTheDocument();
    expect(screen.getByText('Error interno del servidor')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /reintentar/i })).toBeInTheDocument();
  });

  it('reintenta la carga al pulsar Reintentar', async () => {
    const user = setupUser();
    let attempt = 0;
    const { calls } = makeFetch({
      getResponse: () => {
        attempt += 1;
        return attempt === 1
          ? jsonResponse(500, { error: 'boom' })
          : jsonResponse(200, fixture);
      },
    });
    renderForm();

    await user.click(await screen.findByRole('button', { name: /reintentar/i }));
    expect(await screen.findByRole('tab', { name: /general/i })).toBeInTheDocument();
    expect(calls.filter((c) => c.method === 'GET').length).toBe(2);
  });

  it('muestra estado vacío si no hay ajustes', async () => {
    makeFetch({ getResponse: () => jsonResponse(200, { categories: {} }) });
    renderForm();

    expect(await screen.findByText('No hay ajustes disponibles.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /guardar/i })).toBeDisabled();
  });
});

describe('SettingsForm: secciones y campos', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('agrupa las categorías en secciones lógicas (incluidas las desconocidas)', async () => {
    makeFetch();
    renderForm();

    const tabs = await screen.findAllByRole('tab');
    expect(tabs.map((t) => t.textContent?.trim())).toEqual([
      'General',
      'SEO',
      'Autenticación (OIDC)',
      'Integraciones',
      'Contacto',
      'Custom_cat',
    ]);
  });

  it('renderiza los controles de la sección General con etiquetas amigables y orden alfabético', async () => {
    const user = setupUser();
    makeFetch();
    renderForm();

    await screen.findByRole('tab', { name: /General/i });
    // Subgrupos General y SEO (la sección agrupa dos categorías)
    expect(screen.getByRole('heading', { name: 'General' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'SEO' })).toBeInTheDocument();

    expect(screen.getByRole('textbox', { name: /título del sitio/i })).toHaveValue('Mi blog');
    expect(screen.getByRole('spinbutton', { name: /posts por página/i })).toHaveValue('10');
    expect(
      screen.getByRole('switch', { name: /general\.comments_enabled/ }),
    ).toHaveAttribute('aria-checked', 'true');
    const robots = screen.getByLabelText('robots.txt');
    expect(robots.tagName).toBe('TEXTAREA');
    expect(robots).toHaveValue('User-agent: *\nDisallow: /admin/');

    // La sección integraciones no está montada hasta activarla
    expect(screen.queryByRole('button', { name: /probar correo/i })).not.toBeInTheDocument();

    // Tooltip de ayuda del catálogo
    const help = screen.getByLabelText(/ayuda sobre título del sitio/i);
    await user.hover(help);
    expect(
      await screen.findByText(/nombre del sitio mostrado en la cabecera/i),
    ).toBeInTheDocument();

    await openTab(user, /contacto/i);
    expect(screen.getByRole('textbox', { name: 'contact_webhook_url' })).toHaveValue(
      'https://hook.example.com',
    );
  });

  it('muestra las pestañas en vertical en escritorio y en horizontal (desplazable) en móvil', async () => {
    makeFetch();
    const spy = vi.spyOn(Grid, 'useBreakpoint').mockReturnValue({ md: true } as never);
    const { container, unmount } = renderForm();
    await screen.findByRole('tab', { name: /general/i });
    expect(container.querySelector('.ant-tabs')).toHaveClass('ant-tabs-left');
    unmount();

    spy.mockReturnValue({ md: false } as never);
    const mobile = renderForm();
    await screen.findByRole('tab', { name: /general/i });
    expect(mobile.container.querySelector('.ant-tabs')).toHaveClass('ant-tabs-top');
  });
});

describe('SettingsForm: secretos enmascarados', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('un secreto con valor se muestra vacío con placeholder enmascarado e indicador Guardado', async () => {
    const user = setupUser();
    makeFetch();
    renderForm();

    await openTab(user, /integraciones/i);
    const apiKey = await screen.findByLabelText('Clave de API');
    expect(apiKey).toHaveValue('');
    expect(apiKey).toHaveAttribute('type', 'password');
    expect(apiKey).toHaveAttribute('placeholder', MASKED_SECRET);
    expect(screen.getAllByText('Guardado').length).toBe(2);
  });

  it('un secreto sin valor muestra placeholder "Sin valor" e indicador "Sin guardar"', async () => {
    const user = setupUser();
    makeFetch();
    renderForm();

    await openTab(user, /autenticación/i);
    const sessionSecret = await screen.findByLabelText('Secreto de sesión');
    expect(sessionSecret).toHaveValue('');
    expect(sessionSecret).toHaveAttribute('placeholder', 'Sin valor');
    expect(screen.getByText('Sin guardar')).toBeInTheDocument();
  });

  it('al guardar sin tocar los secretos NO se envía la máscara en el PUT', async () => {
    const user = setupUser();
    const { calls } = makeFetch();
    renderForm();

    await screen.findByRole('tab', { name: /general/i });
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Ajustes guardados')).toBeInTheDocument();

    const body = putBody(calls);
    expect(body).not.toHaveProperty('mail.api_key');
    expect(body).not.toHaveProperty('matrix.access_token');
    expect(body).not.toHaveProperty('auth.session_secret');
    expect(JSON.stringify(body)).not.toContain('•');
    // Los no secretos sí se envían con su valor actual
    expect(body['general.site_title']).toBe('Mi blog');
    expect(body['general.comments_enabled']).toBe('true');
    expect(body['seo.robots_txt']).toBe('User-agent: *\nDisallow: /admin/');
    expect(body['mail.api_url']).toBe('https://apimail.example.com');
  });

  it('un secreto modificado se envía con su valor nuevo y los no tocados siguen omitidos', async () => {
    const user = setupUser();
    const { calls } = makeFetch();
    renderForm();

    await openTab(user, /integraciones/i);
    const apiKey = await screen.findByLabelText('Clave de API');
    await user.type(apiKey, 'nueva-clave');
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Ajustes guardados')).toBeInTheDocument();

    const body = putBody(calls);
    expect(body['mail.api_key']).toBe('nueva-clave');
    expect(body).not.toHaveProperty('matrix.access_token');
  });

  it('vaciar un secreto tras tocarlo envía cadena vacía (borrado explícito)', async () => {
    const user = setupUser();
    const { calls } = makeFetch();
    renderForm();

    await openTab(user, /integraciones/i);
    const apiKey = await screen.findByLabelText('Clave de API');
    await user.type(apiKey, 'x');
    await user.clear(apiKey);
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Ajustes guardados')).toBeInTheDocument();

    expect(putBody(calls)['mail.api_key']).toBe('');
  });

  it('tocar un secreto y dejarlo vacío envía "" (limpiar) y nunca la máscara', async () => {
    const user = setupUser();
    const { calls } = makeFetch();
    renderForm();

    await openTab(user, /integraciones/i);
    const apiKey = await screen.findByLabelText('Clave de API');
    await user.click(apiKey);
    await user.type(apiKey, 'a');
    await user.keyboard('{Backspace}');
    expect(apiKey).toHaveValue('');
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Ajustes guardados')).toBeInTheDocument();

    const body = putBody(calls);
    expect(body['mail.api_key']).toBe('');
    expect(body).not.toHaveProperty('matrix.access_token');
    expect(JSON.stringify(body)).not.toContain('•');
  });
});

describe('SettingsForm: guardado', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('guarda con PUT, invalida la caché (refetch) y avisa con onSaved', async () => {
    const user = setupUser();
    const onSaved = vi.fn();
    const { calls } = makeFetch();
    renderForm({ onSaved });

    await screen.findByRole('tab', { name: /general/i });
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Ajustes guardados')).toBeInTheDocument();

    expect(calls.filter((c) => c.method === 'PUT')).toHaveLength(1);
    await waitFor(() => {
      expect(calls.filter((c) => c.method === 'GET').length).toBeGreaterThanOrEqual(2);
    });
    expect(onSaved).toHaveBeenCalledTimes(1);
  });

  it('muestra el error del backend (400) al guardar', async () => {
    const user = setupUser();
    makeFetch({ putResponse: () => jsonResponse(400, { error: 'URL de la API inválida' }) });
    renderForm();

    await screen.findByRole('tab', { name: /general/i });
    await user.click(screen.getByRole('button', { name: /guardar/i }));

    expect(await screen.findByText('URL de la API inválida')).toBeInTheDocument();
    expect(screen.queryByText('Ajustes guardados')).not.toBeInTheDocument();
  });

  it('deshabilita/loading el botón Guardar mientras el PUT está en vuelo', async () => {
    const user = setupUser();
    let resolvePut!: (r: Response) => void;
    vi.stubGlobal(
      'fetch',
      vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
        if (init?.method === 'PUT') {
          return await new Promise<Response>((resolve) => {
            resolvePut = resolve;
          });
        }
        return jsonResponse(200, fixture);
      }),
    );
    renderForm();

    await screen.findByRole('tab', { name: /general/i });
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    // delay:null (issue #91) altera el flush de React: el estado loading es
    // intermedio y asíncrono; waitFor lo observa sin depender de temporización.
    await waitFor(() =>
      expect(screen.getByRole('button', { name: /guardar/i })).toHaveClass('ant-btn-loading'),
    );

    resolvePut(jsonResponse(200, { ok: true }));
    expect(await screen.findByText('Ajustes guardados')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /guardar/i })).not.toHaveClass('ant-btn-loading');
  });

  it('renderiza robots.txt como textarea y envía su nuevo valor', async () => {
    const user = setupUser();
    const { calls } = makeFetch();
    renderForm();

    await screen.findByRole('tab', { name: /general/i });
    const robots = screen.getByLabelText('robots.txt');
    await user.clear(robots);
    await user.type(robots, 'User-agent: *');
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Ajustes guardados')).toBeInTheDocument();
    expect(putBody(calls)['seo.robots_txt']).toBe('User-agent: *');
  });
});

describe('SettingsForm: botones Probar de integración', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('Probar Correo hace POST a /test/mail con los valores del form (secreto no tocado = máscara resuelta por el backend)', async () => {
    const user = setupUser();
    const { calls } = makeFetch({
      postResponse: () => jsonResponse(200, { ok: false, error: 'Test Mail: HTTP 401' }),
    });
    renderForm();

    await openTab(user, /integraciones/i);
    const apiUrl = await screen.findByRole('textbox', { name: /url de la api/i });
    await user.clear(apiUrl);
    await user.type(apiUrl, 'https://nuevo.example.com');

    expect(screen.getAllByRole('button', { name: /probar/i })).toHaveLength(2);
    await user.click(screen.getByRole('button', { name: /probar correo/i }));

    expect(await screen.findByText('Test Mail: HTTP 401')).toBeInTheDocument();

    const post = calls.find((c) => c.method === 'POST');
    expect(post?.url).toBe('/api/admin/settings/test/mail');
    expect(post?.body).toEqual({
      api_url: 'https://nuevo.example.com',
      api_key: MASKED_SECRET,
    });
    // Probar no persiste nada
    expect(calls.some((c) => c.method === 'PUT')).toBe(false);
  });

  it('Probar Matrix envía los campos del contrato con el token enmascarado', async () => {
    const user = setupUser();
    const { calls } = makeFetch();
    renderForm();

    await openTab(user, /integraciones/i);
    await user.click(screen.getByRole('button', { name: /probar matrix/i }));
    expect(await screen.findByText('Conexión correcta')).toBeInTheDocument();

    const post = calls.find((c) => c.method === 'POST');
    expect(post?.url).toBe('/api/admin/settings/test/matrix');
    expect(post?.body).toEqual({
      homeserver: 'https://matrix.example.com',
      room_id: '!sala:example.com',
      access_token: MASKED_SECRET,
    });
  });

  it('si el secreto no tiene valor guardado la prueba envía cadena vacía', async () => {
    const user = setupUser();
    const sinSecreto: SettingsResponse = {
      categories: {
        ...fixture.categories,
        mail: (fixture.categories['mail'] ?? []).map((s) =>
          s.key === 'mail.api_key'
            ? { key: s.key, is_secret: true, category: 'mail', has_value: false }
            : s,
        ),
      },
    };
    const { calls } = makeFetch({
      getResponse: () => jsonResponse(200, sinSecreto),
      postResponse: () => jsonResponse(200, { ok: false, error: 'Credenciales de correo inválidas' }),
    });
    renderForm();

    await openTab(user, /integraciones/i);
    await user.click(screen.getByRole('button', { name: /probar correo/i }));
    expect(await screen.findByText('Credenciales de correo inválidas')).toBeInTheDocument();
    expect(calls.find((c) => c.method === 'POST')?.body).toEqual({
      api_url: 'https://apimail.example.com',
      api_key: '',
    });
  });

  it('muestra el error parseado si el POST de prueba responde 400', async () => {
    const user = setupUser();
    makeFetch({
      postResponse: () => jsonResponse(400, { error: 'Credenciales inválidas o incompletas' }),
    });
    renderForm();

    await openTab(user, /integraciones/i);
    await user.click(screen.getByRole('button', { name: /probar correo/i }));
    expect(await screen.findByText('Credenciales inválidas o incompletas')).toBeInTheDocument();
  });
});
