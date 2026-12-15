import { vi } from 'vitest';
import type { CssThemeSummary, CssThemeDetail, CssThemeVersion } from '../types/cssThemes';

export const CSS_THEME_NAMES = ['clarete', 'travertino'] as const;

export const CLARETE_CSS = 'body { color: #111; }';
export const TRAVERTINO_CSS = 'h1 { color: teal; }';

// Versión 1 de clarete tiene un contenido distinto al actual (v3):
// permite verificar que restaurar/recuperar cambia de verdad el CSS.
export const CLARETE_V1_CSS = 'body { color: #001; } /* v1 */';
export const CLARETE_V2_CSS = 'body { color: #002; } /* v2 */';
// Original embebido de clarete (el que devuelve el backend como `embedded_source`;
// para `global` sería el contenido de `main.css`).
export const CLARETE_EMBEDDED_SOURCE = 'body { color: #000; } /* embebido original */';

export function jsonResponse(body: unknown, status = 200): Response {
  return {
    ok: status >= 200 && status < 300,
    status,
    json: async () => body,
    text: async () => JSON.stringify(body),
  } as Response;
}

export interface Call {
  url: string;
  method: string;
  body: unknown;
}

export interface MockOptions {
  failPut?: boolean;
  failCreate?: boolean;
  failDetailFor?: string;
  /** Precarga un tema CSS ad-hoc existente con ese nombre. */
  seedCustomTheme?: string;
  /** Precarga varios temas CSS ad-hoc (para escenarios de paginación). */
  seedCustomThemes?: string[];
}

export function bodyRecord(body: unknown): Record<string, unknown> {
  return body && typeof body === 'object' ? (body as Record<string, unknown>) : {};
}

/** Mock con estado: guardar/restaurar/reset mutan detalle, versiones y lista. */
export function setupFetch(options: MockOptions = {}) {
  const summaries: Record<string, CssThemeSummary> = {};
  const details: Record<string, CssThemeDetail> = {};
  const versions: Record<string, CssThemeVersion[]> = {};

  // Temas embebidos (por defecto)
  summaries.clarete = {
    name: 'clarete',
    version: 3,
    is_active: true,
    is_embedded: true,
    description: 'Tema por defecto',
    updated_at: '2026-12-12T10:00:00Z',
  };
  details.clarete = {
    name: 'clarete',
    version: 3,
    css_content: CLARETE_CSS,
    is_active: true,
    is_embedded: true,
    description: 'Tema por defecto',
    updated_at: '2026-12-12T10:00:00Z',
    embedded_source: CLARETE_EMBEDDED_SOURCE,
  };
  versions.clarete = [
    { version: 3, note: 'tercera versión', created_at: '2026-12-12T10:00:00Z', created_by: 'admin', css_content: CLARETE_CSS },
    { version: 2, note: 'segunda versión', created_at: '2026-12-11T10:00:00Z', created_by: 'admin', css_content: CLARETE_V2_CSS },
    { version: 1, note: 'primera versión', created_at: '2026-12-10T10:00:00Z', created_by: 'admin', css_content: CLARETE_V1_CSS },
  ];

  summaries.travertino = {
    name: 'travertino',
    version: 1,
    is_active: false,
    is_embedded: true,
    description: 'Tema claro editorial',
    updated_at: '2026-12-11T11:00:00Z',
  };
  details.travertino = {
    name: 'travertino',
    version: 1,
    css_content: TRAVERTINO_CSS,
    is_active: false,
    is_embedded: true,
    description: 'Tema claro editorial',
    updated_at: '2026-12-11T11:00:00Z',
    embedded_source: TRAVERTINO_CSS,
  };
  versions.travertino = [
    { version: 1, note: 'primera versión', created_at: '2026-12-11T11:00:00Z', created_by: 'admin', css_content: TRAVERTINO_CSS },
  ];

  const seedCustomNames = [
    ...(options.seedCustomTheme ? [options.seedCustomTheme] : []),
    ...(options.seedCustomThemes ?? []),
  ];
  for (const name of seedCustomNames) {
    summaries[name] = {
      name,
      version: 1,
      is_active: false,
      is_embedded: false,
      description: 'Recién creado',
      updated_at: '2026-12-13T09:00:00Z',
    };
    details[name] = {
      name,
      version: 1,
      css_content: `/* ${name} */`,
      is_active: false,
      is_embedded: false,
      description: 'Recién creado',
      updated_at: '2026-12-13T09:00:00Z',
    };
    versions[name] = [
      { version: 1, note: 'creación', created_at: '2026-12-13T09:00:00Z', created_by: 'admin', css_content: `/* ${name} */` },
    ];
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

    const listMatch = /^\/api\/admin\/css$/.exec(url);
    const listQueryMatch = /^\/api\/admin\/css\?/.exec(url);
    const detailMatch = /^\/api\/admin\/css\/([^/]+)$/.exec(url);
    const versionsMatch = /^\/api\/admin\/css\/([^/]+)\/versions$/.exec(url);
    const restoreMatch = /^\/api\/admin\/css\/([^/]+)\/versions\/(\d+)\/restore$/.exec(url);
    const resetMatch = /^\/api\/admin\/css\/([^/]+)\/reset$/.exec(url);
    const activateMatch = /^\/api\/admin\/css\/([^/]+)\/activate$/.exec(url);

    if ((listMatch || listQueryMatch) && method === 'GET') {
      const query = new URLSearchParams(listQueryMatch ? url.split('?')[1] ?? '' : '');
      const all = Object.values(summaries);
      const total = all.length;
      const parsedLimit = query.get('limit') !== null ? Number(query.get('limit')) : null;
      const parsedOffset = query.get('offset') !== null ? Number(query.get('offset')) : null;
      const limit =
        parsedLimit !== null && Number.isFinite(parsedLimit) && parsedLimit > 0 ? parsedLimit : 20;
      const offset =
        parsedOffset !== null && Number.isFinite(parsedOffset) ? Math.max(0, parsedOffset) : 0;
      const page = all.slice(offset, offset + limit);
      return jsonResponse({ items: page, total, limit, offset });
    }
    if (url === '/api/admin/css' && method === 'POST') {
      const name = typeof record.name === 'string' ? record.name : '';
      const css_content = typeof record.css_content === 'string' ? record.css_content : '';
      const note = typeof record.note === 'string' && record.note ? record.note : null;
      if (options.failCreate) {
        return jsonResponse({ error: 'error del servidor al crear el tema CSS' }, 400);
      }
      // Validación de nombre: slug, máx 64, no "active"
      if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(name) || name.length > 64 || name === 'active') {
        return jsonResponse({ error: 'nombre de tema CSS no válido' }, 400);
      }
      if (summaries[name]) {
        return jsonResponse({ error: 'ya existe un tema CSS con ese nombre' }, 409);
      }
      if (!css_content.trim()) {
        return jsonResponse({ error: 'CSS es obligatorio' }, 400);
      }
      summaries[name] = {
        name,
        version: 1,
        is_active: false,
        is_embedded: false,
        description: null,
        updated_at: '2026-12-13T12:00:00Z',
      };
      details[name] = {
        name,
        version: 1,
        css_content,
        is_active: false,
        is_embedded: false,
        description: null,
        updated_at: '2026-12-13T12:00:00Z',
      };
      versions[name] = [
        {
          version: 1,
          note,
          created_at: '2026-12-13T12:00:00Z',
          created_by: 'admin',
          css_content,
        },
      ];
      return jsonResponse({ name, version: 1 }, 201);
    }
    if (detailMatch && method === 'DELETE') {
      const name = decodeURIComponent(detailMatch[1] ?? '');
      const summary = summaries[name];
      if (!summary) return jsonResponse({ error: 'no encontrado' }, 404);
      if (summary.is_embedded) {
        return jsonResponse({ error: 'no se puede borrar un tema embebido' }, 400);
      }
      delete summaries[name];
      delete details[name];
      delete versions[name];
      return jsonResponse({ ok: true }, 200);
    }
    if (activateMatch && method === 'POST') {
      const name = decodeURIComponent(activateMatch[1] ?? '');
      const summary = summaries[name];
      if (!summary) return jsonResponse({ error: 'no encontrado' }, 404);
      // Activar este tema, desactivar los demás
      for (const key of Object.keys(summaries)) {
        summaries[key].is_active = key === name;
        if (details[key]) details[key].is_active = key === name;
      }
      return jsonResponse({ ok: true, name }, 200);
    }
    if (detailMatch && method === 'GET') {
      const name = decodeURIComponent(detailMatch[1] ?? '');
      if (options.failDetailFor === name) {
        return jsonResponse({ error: `no se pudo cargar ${name}` }, 404);
      }
      return details[name]
        ? jsonResponse(details[name])
        : jsonResponse({ error: 'no encontrado' }, 404);
    }
    if (detailMatch && method === 'PUT') {
      if (options.failPut) {
        return jsonResponse({ error: 'CSS inválido' }, 400);
      }
      const name = decodeURIComponent(detailMatch[1] ?? '');
      const detail = details[name];
      if (!detail) return jsonResponse({ error: 'no encontrado' }, 404);
      const nextVersion = (detail.version ?? 0) + 1;
      detail.css_content = String(record.css_content ?? '');
      detail.version = nextVersion;
      detail.updated_at = '2026-12-13T11:00:00Z';
      summaries[name] = {
        ...summaries[name],
        version: nextVersion,
        updated_at: detail.updated_at,
      };
      versions[name] = [
        {
          version: nextVersion,
          note: typeof record.note === 'string' && record.note ? record.note : null,
          created_at: detail.updated_at,
          created_by: 'admin',
          css_content: String(record.css_content ?? ''),
        },
        ...(versions[name] ?? []),
      ];
      return jsonResponse({ name, version: nextVersion });
    }
    if (versionsMatch && method === 'GET') {
      const name = decodeURIComponent(versionsMatch[1] ?? '');
      return jsonResponse(versions[name] ?? []);
    }
    if (restoreMatch && method === 'POST') {
      const name = decodeURIComponent(restoreMatch[1] ?? '');
      const detail = details[name];
      const target = (versions[name] ?? []).find((v) => v.version === Number(restoreMatch[2]));
      if (!detail || !target) return jsonResponse({ error: 'no encontrado' }, 404);
      const nextVersion = (detail.version ?? 0) + 1;
      detail.css_content = target.css_content ?? detail.css_content;
      detail.version = nextVersion;
      detail.updated_at = '2026-12-13T11:00:00Z';
      summaries[name] = {
        ...summaries[name],
        version: nextVersion,
        updated_at: detail.updated_at,
      };
      versions[name] = [
        {
          version: nextVersion,
          note: `restore v${target.version}`,
          created_at: detail.updated_at,
          created_by: 'admin',
          css_content: target.css_content ?? '',
        },
        ...(versions[name] ?? []),
      ];
      return jsonResponse({ name, version: nextVersion });
    }
    if (resetMatch && method === 'POST') {
      const name = decodeURIComponent(resetMatch[1] ?? '');
      const detail = details[name];
      if (!detail) return jsonResponse({ error: 'no encontrado' }, 404);
      if (!detail.is_embedded) {
        return jsonResponse({ error: 'solo temas embebidos pueden restablecerse' }, 400);
      }
      // Para temas embebidos, el "original" es `embedded_source` (p. ej. main.css
      // para `global`). La nueva versión de historial conserva ese contenido.
      const nextVersion = (detail.version ?? 0) + 1;
      const originalCss = detail.embedded_source ?? detail.css_content;
      detail.css_content = originalCss;
      detail.version = nextVersion;
      detail.updated_at = '2026-12-13T11:00:00Z';
      summaries[name] = {
        ...summaries[name],
        version: nextVersion,
        updated_at: detail.updated_at,
      };
      versions[name] = [
        {
          version: nextVersion,
          note: 'reset al original',
          created_at: detail.updated_at,
          created_by: 'admin',
          css_content: originalCss,
        },
        ...(versions[name] ?? []),
      ];
      return jsonResponse({ name, version: nextVersion });
    }
    return jsonResponse({ error: 'ruta no mockeada' }, 404);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}