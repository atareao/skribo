import { describe, it, expect, vi, afterEach } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { Grid } from 'antd';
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

async function clickTab(user: ReturnType<typeof userEvent.setup>, name: RegExp | string) {
  await user.click(await screen.findByRole('tab', { name }));
}

function mockBreakpoint(breakpoints: Partial<Record<string, boolean>>) {
  vi.spyOn(Grid, 'useBreakpoint').mockReturnValue(breakpoints as never);
}

describe('Settings: formulario por categorías', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('renderiza los ajustes agrupados por categoría con sus controles', async () => {
    const user = userEvent.setup();
    stubFetch();
    render(<Settings />);

    // Pestañas de categoría (etiquetas amigables)
    expect(await screen.findByRole('tab', { name: /general/i })).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: /correo/i })).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: /autenticación/i })).toBeInTheDocument();

    // Tab General: texto, etiqueta amigable y control
    await clickTab(user, /general/i);
    expect(screen.getByRole('textbox', { name: /título del sitio/i })).toHaveValue('Mi blog');
    expect(screen.getByText('Título del sitio')).toBeInTheDocument();
    // Numérico conocido → InputNumber con el valor
    expect(screen.getByRole('spinbutton', { name: /posts por página/i })).toHaveValue('10');
    // Booleano → Switch activado (clave no catalogada: fallback a la clave)
    const sw = screen.getByRole('switch', { name: /general\.comments_enabled/ });
    expect(sw).toHaveAttribute('aria-checked', 'true');

    // Tab Correo: campos y switch desactivado
    await clickTab(user, /correo/i);
    expect(screen.getByRole('textbox', { name: /url de la api/i })).toHaveValue('https://apimail.example.com');
    expect(screen.getByRole('switch', { name: /activado/i })).toHaveAttribute(
      'aria-checked',
      'false',
    );
  });

  it('muestra los secretos enmascarados y nunca el valor real', async () => {
    const user = userEvent.setup();
    stubFetch();
    render(<Settings />);

    await clickTab(user, /correo/i);
    const apiKey = await screen.findByLabelText('Clave de API');
    expect(apiKey).toHaveValue(MASKED_SECRET);
    expect(apiKey).toHaveAttribute('type', 'password');
    expect(MASKED_SECRET).toHaveLength(12);

    // Sin valor guardado: campo vacío, sin máscara previa
    await clickTab(user, /autenticación/i);
    const sessionSecret = screen.getByLabelText('Secreto de sesión');
    expect(sessionSecret).toHaveValue('');
  });

  it('al guardar sin tocar el secreto envía la máscara literal (el backend la ignora)', async () => {
    const user = userEvent.setup();
    const fetchMock = stubFetch();
    render(<Settings />);

    await clickTab(user, /correo/i);
    await screen.findByLabelText('Clave de API');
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

    await clickTab(user, /correo/i);
    const apiKey = await screen.findByLabelText('Clave de API');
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

    await clickTab(user, /correo/i);
    await screen.findByRole('textbox', { name: /url de la api/i });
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

    await clickTab(user, /general/i);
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

    await clickTab(user, /correo/i);
    await screen.findByRole('textbox', { name: /url de la api/i });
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

    await clickTab(user, /correo/i);
    const apiKey = await screen.findByLabelText('Clave de API');
    expect(apiKey).toHaveAttribute('placeholder', MASKED_SECRET);

    await user.clear(apiKey);
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText(/ajustes guardados/i)).toBeInTheDocument();

    // Tras guardar vacío, no debe quedar la máscara como placeholder obsoleto.
    expect(screen.getByLabelText('Clave de API')).toHaveValue('');
    expect(screen.getByLabelText('Clave de API')).toHaveAttribute('placeholder', 'Sin valor');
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
    vi.restoreAllMocks();
  });

  it('Probar mail hace POST a /test/mail con {api_url, api_key} actuales del form (sin guardar) y muestra el error del backend', async () => {
    const user = userEvent.setup();
    const fetchMock = stubTestFetch(200, {
      ok: false,
      error: 'Validación de formato OK, pero llamada real no implementada (TODO)',
    });
    render(<Settings />);

    await clickTab(user, /correo/i);
    const apiUrl = await screen.findByRole('textbox', { name: /url de la api/i });
    await user.clear(apiUrl);
    await user.type(apiUrl, 'https://nuevo.example.com');

    // Solo mail es categoría de integración en el fixture: un único botón Probar (dentro de la pestaña activa)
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

    await clickTab(user, /correo/i);
    await screen.findByRole('textbox', { name: /url de la api/i });
    await user.click(screen.getByRole('button', { name: /probar mail/i }));

    expect(await screen.findByText(/conexión correcta/i)).toBeInTheDocument();
  });

  it('parsea el cuerpo {error} cuando el POST de prueba responde 400', async () => {
    const user = userEvent.setup();
    stubTestFetch(400, { error: 'Credenciales inválidas o incompletas' });
    render(<Settings />);

    await clickTab(user, /correo/i);
    await screen.findByRole('textbox', { name: /url de la api/i });
    await user.click(screen.getByRole('button', { name: /probar mail/i }));

    expect(
      await screen.findByText('Credenciales inválidas o incompletas'),
    ).toBeInTheDocument();
  });
});

describe('Settings: pestañas, orden y etiquetas amigables', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('muestra pestañas ordenadas alfabéticamente por etiqueta y solo los campos de la pestaña activa', async () => {
    const user = userEvent.setup();
    stubFetch();
    render(<Settings />);

    const tabs = await screen.findAllByRole('tab');
    const names = tabs.map((t) => t.textContent?.trim());
    // fixture: auth, general, mail -> Autenticación, Correo, General
    expect(names).toEqual(['Autenticación', 'Correo', 'General']);

    // Por defecto la primera pestaña (Autenticación) está activa: solo sus campos.
    expect(screen.getByLabelText('Secreto de sesión')).toBeVisible();
    expect(screen.queryByRole('textbox', { name: /url de la api/i })).not.toBeInTheDocument();
    expect(screen.queryByRole('textbox', { name: /título del sitio/i })).not.toBeInTheDocument();

    // Al cambiar a Correo, se ven sus campos y Autenticación deja de verse.
    await clickTab(user, /correo/i);
    expect(screen.getByRole('textbox', { name: /url de la api/i })).toBeVisible();
    expect(screen.getByLabelText('Secreto de sesión')).not.toBeVisible();
  });

  it('ordena los campos alfabéticamente por etiqueta amigable dentro de la pestaña', async () => {
    const user = userEvent.setup();
    stubFetch();
    render(<Settings />);

    await clickTab(user, /correo/i);
    // Etiquetas del panel de Correo, en orden DOM. Antd/Windows oculta los
    // paneles inactivos con aria-hidden; el activo no lo lleva.
    const panels = Array.from(document.querySelectorAll('[role="tabpanel"]'));
    const panelCorreo = panels.find((p) => p.getAttribute('aria-hidden') !== 'true');
    expect(panelCorreo).toBeDefined();
    const labels = Array.from(
      (panelCorreo as HTMLElement).querySelectorAll('label > span'),
    )
      .map((el) => el.textContent?.trim())
      .filter(Boolean);

    expect(labels).toEqual([
      'Activado', // mail.enabled
      'Clave de API', // mail.api_key
      'Correo remitente', // mail.from_email
      'Nombre remitente', // mail.from_name
      'URL de la API', // mail.api_url
    ]);
  });

  it('muestra etiqueta amigable y tooltip de ayuda por campo conocido', async () => {
    const user = userEvent.setup();
    stubFetch();
    render(<Settings />);

    await clickTab(user, /general/i);
    // Etiqueta amigable visible (no la clave técnica)
    expect(screen.getByText('Título del sitio')).toBeInTheDocument();
    expect(screen.queryByText('general.site_title')).not.toBeInTheDocument();

    // Icono de ayuda con tooltip
    const help = screen.getByLabelText(/ayuda sobre título del sitio/i);
    await user.hover(help);
    expect(
      await screen.findByText(/nombre del sitio mostrado en la cabecera/i),
    ).toBeInTheDocument();
  });

  it('el icono de ayuda es enfocable por teclado y muestra el tooltip al recibir foco', async () => {
    stubFetch();
    render(<Settings />);

    await clickTab(userEvent.setup(), /general/i);
    const help = await screen.findByLabelText(/ayuda sobre título del sitio/i);

    // Alcanzable por teclado y con semántica de imagen.
    expect(help).toHaveAttribute('tabindex', '0');
    expect(help).toHaveAttribute('role', 'img');

    help.focus();
    expect(help).toHaveFocus();
    expect(
      await screen.findByText(/nombre del sitio mostrado en la cabecera/i),
    ).toBeInTheDocument();
  });

  it('usa la clave como fallback cuando no hay entrada en el catálogo (sin icono de ayuda)', async () => {
    const user = userEvent.setup();
    stubFetch();
    render(<Settings />);

    await clickTab(user, /general/i);
    // general.comments_enabled no está catalogado: se muestra la clave y no hay tooltip.
    expect(screen.getByText('general.comments_enabled')).toBeInTheDocument();
    expect(
      screen.queryByLabelText(/ayuda sobre general\.comments_enabled/i),
    ).not.toBeInTheDocument();
  });

  it('en escritorio (md=true) las pestañas se muestran en disposición vertical (start/left)', async () => {
    mockBreakpoint({ md: true });
    stubFetch();
    const { container } = render(<Settings />);

    await screen.findByRole('tab', { name: /general/i });
    const tabs = container.querySelector('.ant-tabs');
    expect(tabs).toHaveClass('ant-tabs-left');
  });

  it('en móvil (<768px, md=false) las pestañas se muestran en disposición horizontal (top)', async () => {
    mockBreakpoint({ md: false });
    stubFetch();
    const { container } = render(<Settings />);

    await screen.findByRole('tab', { name: /general/i });
    const tabs = container.querySelector('.ant-tabs');
    expect(tabs).toHaveClass('ant-tabs-top');
    expect(tabs).not.toHaveClass('ant-tabs-left');
  });
});

const seoFixture: SettingsResponse = {
  categories: {
    seo: [
      {
        key: 'seo.robots_txt',
        value: 'User-agent: *\nDisallow: /admin/',
        is_secret: false,
        category: 'seo',
      },
      {
        key: 'seo.google_site_verification',
        value: 'google-token',
        is_secret: false,
        category: 'seo',
      },
      {
        key: 'seo.bing_site_verification',
        value: 'bing-token',
        is_secret: false,
        category: 'seo',
      },
      {
        key: 'seo.title_template',
        value: '{page_title} - {site_name}',
        is_secret: false,
        category: 'seo',
      },
    ],
  },
};

function stubSeoFetch() {
  const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
    if (init?.method === 'PUT') {
      return jsonResponse(200, {});
    }
    return jsonResponse(200, seoFixture);
  });
  vi.stubGlobal('fetch', fetchMock);
  return fetchMock;
}

describe('Settings: categoría SEO', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('renderiza seo.robots_txt como textarea y el resto de campos SEO como inputs normales, con el label asociado', async () => {
    const user = userEvent.setup();
    stubSeoFetch();
    render(<Settings />);

    await clickTab(user, /seo/i);

    // Multilínea: textarea asociado a su etiqueta (htmlFor/id = clave completa).
    const robots = await screen.findByLabelText('robots.txt');
    expect(robots.tagName).toBe('TEXTAREA');
    expect(robots).toHaveAttribute('id', 'seo.robots_txt');
    expect(robots).toHaveValue('User-agent: *\nDisallow: /admin/');

    // Resto de campos SEO: inputs normales de una línea.
    const google = screen.getByLabelText('Verificación de Google');
    expect(google.tagName).toBe('INPUT');
    expect(google).toHaveValue('google-token');

    const bing = screen.getByLabelText('Verificación de Bing');
    expect(bing.tagName).toBe('INPUT');
    expect(bing).toHaveValue('bing-token');

    const titleTemplate = screen.getByLabelText('Plantilla de título');
    expect(titleTemplate.tagName).toBe('INPUT');
    expect(titleTemplate).toHaveValue('{page_title} - {site_name}');
  });

  it('editar el textarea de robots.txt y guardar envía el nuevo valor (y conserva el resto de SEO)', async () => {
    const user = userEvent.setup();
    const fetchMock = stubSeoFetch();
    render(<Settings />);

    await clickTab(user, /seo/i);
    const robots = await screen.findByLabelText('robots.txt');
    expect(robots.tagName).toBe('TEXTAREA');
    await user.clear(robots);
    await user.type(robots, 'User-agent: *');

    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText(/ajustes guardados/i)).toBeInTheDocument();

    const body = putBody(fetchMock);
    expect(body['seo.robots_txt']).toBe('User-agent: *');
    expect(body['seo.google_site_verification']).toBe('google-token');
    expect(body['seo.bing_site_verification']).toBe('bing-token');
    expect(body['seo.title_template']).toBe('{page_title} - {site_name}');
  });
});
