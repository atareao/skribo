import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { fireEvent, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createMemoryRouter, Link, RouterProvider } from 'react-router-dom';
import Templates from './Templates';
import { renderWithProviders } from '../test/renderWithProviders';
import type { TemplateDetail, TemplateSummary, TemplateVersion } from '../types/templates';

const TEMPLATE_NAMES = [
  '404.html',
  'base.html',
  'chapter.html',
  'detail.html',
  'home.html',
  'podcast.html',
  'search.html',
  'software.html',
  'taxonomy.html',
  'tutorial.html',
] as const;

const BASE_EMBEDDED = 'BASE_ORIGINAL';
const BASE_V2 = 'BASE_V2';

function jsonResponse(body: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    json: async () => body,
    text: async () => JSON.stringify(body),
  } as Response;
}

type Call = { url: string; method: string; body: unknown };

interface MockOptions {
  failPut?: boolean;
  failPreview?: boolean;
  failDetailFor?: string;
  /** Emite la variante del backend: sobre {items} + is_modified/current_version/original_source. */
  aliases?: boolean;
}

function bodyRecord(body: unknown): Record<string, unknown> {
  return body && typeof body === 'object' ? (body as Record<string, unknown>) : {};
}

/** Mock con estado: guardar/restaurar/reset mutan detalle, versiones y lista. */
function setupFetch(options: MockOptions = {}) {
  const summaries: Record<string, TemplateSummary> = {};
  const details: Record<string, TemplateDetail> = {};
  const versions: Record<string, TemplateVersion[]> = {};

  for (const name of TEMPLATE_NAMES) {
    const modified = name === 'base.html';
    summaries[name] = {
      name,
      modified,
      version: modified ? 2 : null,
      updated_at: modified ? '2026-12-12T10:00:00Z' : null,
    };
    details[name] = {
      name,
      source: modified ? BASE_V2 : `SOURCE:${name}`,
      embedded_source: name === 'base.html' ? BASE_EMBEDDED : `ORIGINAL:${name}`,
      version: modified ? 2 : null,
      modified,
      updated_at: modified ? '2026-12-12T10:00:00Z' : null,
    };
    versions[name] = modified
      ? [
          { version: 2, note: 'segunda versión', created_at: '2026-12-12T10:00:00Z', source: BASE_V2 },
          { version: 1, note: 'primera versión', created_at: '2026-12-11T09:00:00Z', source: 'BASE_V1' },
        ]
      : [];
  }

  const calls: Call[] = [];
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
    const record = bodyRecord(body);

    const detailMatch = /^\/api\/admin\/templates\/([^/]+)$/.exec(url);
    const versionsMatch = /^\/api\/admin\/templates\/([^/]+)\/versions$/.exec(url);
    const restoreMatch = /^\/api\/admin\/templates\/([^/]+)\/versions\/(\d+)\/restore$/.exec(url);
    const resetMatch = /^\/api\/admin\/templates\/([^/]+)\/reset$/.exec(url);
    const previewMatch = /^\/api\/admin\/templates\/([^/]+)\/preview$/.exec(url);

    const wireSummary = (summary: TemplateSummary) =>
      options.aliases
        ? {
            name: summary.name,
            has_override: summary.modified,
            current_version: summary.version,
            updated_at: summary.updated_at,
            is_modified: summary.modified,
          }
        : summary;

    if (url === '/api/admin/templates' && method === 'GET') {
      const list = TEMPLATE_NAMES.map((name) => wireSummary(summaries[name] as TemplateSummary));
      return jsonResponse(options.aliases ? { items: list } : list);
    }
    if (previewMatch && method === 'POST') {
      if (options.failPreview) {
        return jsonResponse({ error: 'error de render en la vista previa' }, 400);
      }
      return jsonResponse({ html: `<html><body>PREVIEW:${String(record.source)}</body></html>` });
    }
    if (restoreMatch && method === 'POST') {
      const name = decodeURIComponent(restoreMatch[1] ?? '');
      const detail = details[name];
      const target = (versions[name] ?? []).find((v) => v.version === Number(restoreMatch[2]));
      if (!detail || !target) return jsonResponse({ error: 'no encontrado' }, 404);
      const nextVersion = (detail.version ?? 0) + 1;
      detail.source = target.source ?? detail.source;
      detail.version = nextVersion;
      detail.modified = detail.source !== detail.embedded_source;
      detail.updated_at = '2026-12-13T11:00:00Z';
      summaries[name] = { ...summaries[name], version: nextVersion, modified: detail.modified, updated_at: detail.updated_at };
      versions[name] = [
        { version: nextVersion, note: `restore v${target.version}`, created_at: detail.updated_at, source: detail.source },
        ...(versions[name] ?? []),
      ];
      return jsonResponse(detail);
    }
    if (resetMatch && method === 'POST') {
      const name = decodeURIComponent(resetMatch[1] ?? '');
      const detail = details[name];
      if (!detail) return jsonResponse({ error: 'no encontrado' }, 404);
      const nextVersion = (detail.version ?? 0) + 1;
      detail.source = detail.embedded_source;
      detail.version = nextVersion;
      detail.modified = false;
      detail.updated_at = '2026-12-13T11:00:00Z';
      summaries[name] = { ...summaries[name], version: nextVersion, modified: false, updated_at: detail.updated_at };
      versions[name] = [
        { version: nextVersion, note: 'reset al original', created_at: detail.updated_at, source: detail.source },
        ...(versions[name] ?? []),
      ];
      return jsonResponse(detail);
    }
    if (versionsMatch && method === 'GET') {
      const name = decodeURIComponent(versionsMatch[1] ?? '');
      return jsonResponse(versions[name] ?? []);
    }
    if (detailMatch && method === 'GET') {
      const name = decodeURIComponent(detailMatch[1] ?? '');
      if (options.failDetailFor === name) {
        return jsonResponse({ error: `no se pudo cargar ${name}` }, 404);
      }
      return details[name] ? jsonResponse(details[name]) : jsonResponse({ error: 'no encontrado' }, 404);
    }
    if (detailMatch && method === 'PUT') {
      if (options.failPut) {
        return jsonResponse(
          { error: 'sintaxis MiniJinja inválida en la línea 3: etiqueta sin cerrar' },
          400,
        );
      }
      const name = decodeURIComponent(detailMatch[1] ?? '');
      const detail = details[name];
      if (!detail) return jsonResponse({ error: 'no encontrado' }, 404);
      const nextVersion = (detail.version ?? 0) + 1;
      detail.source = String(record.source ?? '');
      detail.version = nextVersion;
      detail.modified = detail.source !== detail.embedded_source;
      detail.updated_at = '2026-12-13T11:00:00Z';
      summaries[name] = { ...summaries[name], version: nextVersion, modified: detail.modified, updated_at: detail.updated_at };
      versions[name] = [
        { version: nextVersion, note: typeof record.note === 'string' ? record.note : null, created_at: detail.updated_at, source: detail.source },
        ...(versions[name] ?? []),
      ];
      return jsonResponse(detail);
    }
    return jsonResponse({ error: 'ruta no mockeada' }, 404);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}

function renderTemplates() {
  const router = createMemoryRouter(
    [
      { path: '/admin', element: <div>Dashboard</div> },
      {
        path: '/admin/templates',
        element: (
          <>
            <Link to="/admin">Ir al dashboard</Link>
            <Templates />
          </>
        ),
      },
    ],
    { initialEntries: ['/admin/templates'] },
  );
  const utils = renderWithProviders(<RouterProvider router={router} />);
  return { ...utils, router };
}

async function openBaseEditor(): Promise<HTMLTextAreaElement> {
  renderTemplates();
  await userEvent.setup().click(await screen.findByRole('button', { name: 'Editar base.html' }));
  const editor = (await screen.findByLabelText('Código fuente de base.html')) as HTMLTextAreaElement;
  await waitFor(() => expect(editor).toHaveValue(BASE_V2));
  return editor;
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('Templates: edición de plantillas públicas', () => {
  it('lista las 10 plantillas con badge de estado, versión y fecha', async () => {
    const { calls } = setupFetch();
    renderTemplates();

    for (const name of TEMPLATE_NAMES) {
      expect(await screen.findByText(name)).toBeInTheDocument();
    }
    expect(screen.getAllByText('Modificada')).toHaveLength(1);
    expect(screen.getAllByText('Original')).toHaveLength(9);
    expect(screen.getByText('2026-12-12T10:00:00Z')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Editar base.html' })).toBeInTheDocument();

    expect(calls.some((c) => c.method === 'GET' && c.url === '/api/admin/templates')).toBe(true);
  });

  it('muestra el HTML de la vista previa en un iframe sandboxeado con srcDoc', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openBaseEditor();

    await user.click(screen.getByRole('button', { name: 'Vista previa' }));

    const iframe = (await screen.findByTitle('Vista previa de base.html')) as HTMLIFrameElement;
    expect(iframe.getAttribute('srcdoc')).toContain(`PREVIEW:${BASE_V2}`);
    expect(iframe).toHaveAttribute('sandbox');
    await waitFor(() => {
      const preview = calls.find((c) => c.method === 'POST' && c.url.includes('/preview'));
      expect(preview).toBeDefined();
      expect(bodyRecord(preview?.body).source).toBe(BASE_V2);
    });
    expect(editor).toHaveValue(BASE_V2);
  });

  it('muestra inline el error 400 al guardar y conserva lo editado', async () => {
    const user = userEvent.setup();
    setupFetch({ failPut: true });
    const editor = await openBaseEditor();

    fireEvent.change(editor, { target: { value: 'BASE_ROTA {{' } });
    await user.click(screen.getByRole('button', { name: 'Guardar' }));

    expect(
      await screen.findByText('sintaxis MiniJinja inválida en la línea 3: etiqueta sin cerrar'),
    ).toBeInTheDocument();
    expect(editor).toHaveValue('BASE_ROTA {{');
  });

  it('muestra inline el error de la vista previa sin perder lo editado', async () => {
    const user = userEvent.setup();
    setupFetch({ failPreview: true });
    const editor = await openBaseEditor();

    fireEvent.change(editor, { target: { value: 'BASE_SIN_PREVIEW' } });
    await user.click(screen.getByRole('button', { name: 'Vista previa' }));

    expect(await screen.findByText('error de render en la vista previa')).toBeInTheDocument();
    expect(editor).toHaveValue('BASE_SIN_PREVIEW');
  });

  it('guarda con PUT incluyendo la nota y limpia el estado sucio tras guardar', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const { router } = renderTemplates();
    await user.click(await screen.findByRole('button', { name: 'Editar base.html' }));
    const editor = (await screen.findByLabelText(
      'Código fuente de base.html',
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(editor).toHaveValue(BASE_V2));

    fireEvent.change(editor, { target: { value: 'BASE_V3' } });
    expect(screen.getByText('Tienes cambios sin guardar')).toBeInTheDocument();
    await user.type(screen.getByLabelText('Nota (opcional)'), 'mi cambio');
    await user.click(screen.getByRole('button', { name: 'Guardar' }));

    await waitFor(() => {
      const put = calls.find((c) => c.method === 'PUT');
      expect(put).toBeDefined();
      expect(put?.url).toBe('/api/admin/templates/base.html');
      expect(bodyRecord(put?.body)).toEqual({ source: 'BASE_V3', note: 'mi cambio' });
    });
    await waitFor(() => {
      expect(screen.queryByText('Tienes cambios sin guardar')).not.toBeInTheDocument();
    });

    // Tras guardar, el guard no debe bloquear la navegación.
    await user.click(screen.getByText('Ir al dashboard'));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin');
    });
    expect(screen.queryByRole('button', { name: 'Salir sin guardar' })).not.toBeInTheDocument();
  }, 20_000);

  it('restaura una versión anterior llamando a la API y recarga el editor', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openBaseEditor();

    await user.click(screen.getByRole('button', { name: 'Restaurar versión 1 de base.html' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, restaurar' }));

    await waitFor(() => {
      expect(
        calls.some(
          (c) => c.method === 'POST' && c.url === '/api/admin/templates/base.html/versions/1/restore',
        ),
      ).toBe(true);
    });
    await waitFor(() => expect(editor).toHaveValue('BASE_V1'));
  }, 20_000);

  it('confirma el cambio de plantilla con cambios sin guardar y solo descarta al aceptar', async () => {
    const user = userEvent.setup();
    setupFetch();
    const editor = await openBaseEditor();

    fireEvent.change(editor, { target: { value: 'BASE_EDITADA_SIN_GUARDAR' } });
    expect(screen.getByText('Tienes cambios sin guardar')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Editar home.html' }));

    expect(await screen.findByRole('button', { name: 'Descartar y cambiar' })).toBeInTheDocument();
    expect(editor).toHaveValue('BASE_EDITADA_SIN_GUARDAR');
    expect(screen.queryByLabelText('Código fuente de home.html')).not.toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Mantener cambios' }));
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Descartar y cambiar' })).not.toBeInTheDocument();
    });
    expect(editor).toHaveValue('BASE_EDITADA_SIN_GUARDAR');

    await user.click(screen.getByRole('button', { name: 'Editar home.html' }));
    await user.click(await screen.findByRole('button', { name: 'Descartar y cambiar' }));

    const homeEditor = (await screen.findByLabelText('Código fuente de home.html')) as HTMLTextAreaElement;
    await waitFor(() => expect(homeEditor).toHaveValue('SOURCE:home.html'));
    expect(screen.queryByLabelText('Código fuente de base.html')).not.toBeInTheDocument();
  }, 20_000);

  it('pide confirmación al restaurar con cambios locales y no restaura si se cancela', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openBaseEditor();

    fireEvent.change(editor, { target: { value: 'BASE_LOCAL_SIN_GUARDAR' } });
    await user.click(screen.getByRole('button', { name: 'Restaurar versión 1 de base.html' }));

    expect(await screen.findByText(/se descartarán/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Sí, restaurar' })).not.toBeInTheDocument();
    });
    expect(
      calls.some((c) => c.method === 'POST' && c.url.includes('/restore')),
    ).toBe(false);
    expect(editor).toHaveValue('BASE_LOCAL_SIN_GUARDAR');

    await user.click(screen.getByRole('button', { name: 'Restaurar versión 1 de base.html' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, restaurar' }));

    await waitFor(() => {
      expect(
        calls.some(
          (c) => c.method === 'POST' && c.url === '/api/admin/templates/base.html/versions/1/restore',
        ),
      ).toBe(true);
    });
    await waitFor(() => expect(editor).toHaveValue('BASE_V1'));
    await waitFor(() => {
      expect(screen.queryByText('Tienes cambios sin guardar')).not.toBeInTheDocument();
    });
  }, 20_000);

  it('al fallar la carga de otra plantilla invalida el editor anterior y no deja guardar', async () => {
    const user = userEvent.setup();
    setupFetch({ failDetailFor: 'home.html' });
    await openBaseEditor();

    await user.click(screen.getByRole('button', { name: 'Editar home.html' }));

    expect(await screen.findByText('no se pudo cargar home.html')).toBeInTheDocument();
    await waitFor(() => {
      expect(screen.queryByLabelText('Código fuente de base.html')).not.toBeInTheDocument();
    });
    expect(screen.queryByRole('button', { name: 'Guardar' })).not.toBeInTheDocument();
  });

  it('resetea slug y vista previa al cambiar de plantilla', async () => {
    const user = userEvent.setup();
    setupFetch();
    await openBaseEditor();

    await user.type(screen.getByLabelText('Slug para la vista previa (opcional)'), 'mi-post');
    await user.click(screen.getByRole('button', { name: 'Vista previa' }));
    expect(await screen.findByTitle('Vista previa de base.html')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Editar 404.html' }));

    const editor404 = (await screen.findByLabelText('Código fuente de 404.html')) as HTMLTextAreaElement;
    await waitFor(() => expect(editor404).toHaveValue('SOURCE:404.html'));
    expect(screen.getByLabelText('Slug para la vista previa (opcional)')).toHaveValue('');
    expect(screen.queryByTitle('Vista previa de base.html')).not.toBeInTheDocument();
  });

  it('restablece el original tras confirmar llamando a reset', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    const editor = await openBaseEditor();

    await user.click(screen.getByRole('button', { name: 'Restablecer original' }));
    await user.click(await screen.findByRole('button', { name: 'Sí, restablecer' }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'POST' && c.url === '/api/admin/templates/base.html/reset'),
      ).toBe(true);
    });
    await waitFor(() => expect(editor).toHaveValue(BASE_EMBEDDED));
  });

  it('bloquea la navegación SPA con cambios sin guardar y permite quedarse o salir', async () => {
    const user = userEvent.setup();
    setupFetch();
    const { router } = renderTemplates();
    await user.click(await screen.findByRole('button', { name: 'Editar base.html' }));
    const editor = (await screen.findByLabelText(
      'Código fuente de base.html',
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(editor).toHaveValue(BASE_V2));

    fireEvent.change(editor, { target: { value: 'BASE_SIN_GUARDAR' } });
    await user.click(screen.getByText('Ir al dashboard'));

    expect(await screen.findByRole('button', { name: 'Salir sin guardar' })).toBeInTheDocument();
    expect(router.state.location.pathname).toBe('/admin/templates');

    await user.click(screen.getByRole('button', { name: 'Quedarme' }));
    // Espera a que el modal se cierre antes de volver a navegar: pulsar el
    // enlace con el reset del blocker aún en vuelo era la fuente del flake.
    await waitFor(() => {
      expect(screen.queryByRole('button', { name: 'Salir sin guardar' })).not.toBeInTheDocument();
    });
    expect(router.state.location.pathname).toBe('/admin/templates');
    await waitFor(() => expect(editor).toHaveValue('BASE_SIN_GUARDAR'));

    await user.click(screen.getByText('Ir al dashboard'));
    await user.click(await screen.findByRole('button', { name: 'Salir sin guardar' }));
    await waitFor(() => {
      expect(router.state.location.pathname).toBe('/admin');
    });
  }, 20_000);
});
