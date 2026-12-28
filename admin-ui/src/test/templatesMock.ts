import { vi } from 'vitest';
import type { TemplateDetail, TemplateSummary, TemplateVersion } from '../types/templates';

export const TEMPLATE_NAMES = [
  '404.html',
  'base.html',
  'contact.html',
  'detail.html',
  'episode.html',
  'home.html',
  'page.html',
  'podcast.html',
  'post.html',
  'search.html',
  'series.html',
  'show.html',
] as const;

export const BASE_EMBEDDED = 'BASE_ORIGINAL';
export const BASE_V2 = 'BASE_V2';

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
  failPreview?: boolean;
  failCreate?: boolean;
  failDetailFor?: string;
  /** Emite la variante del backend: sobre {items} + is_modified/current_version/original_source. */
  aliases?: boolean;
  /** Precarga una plantilla ad-hoc existente con ese nombre. */
  seedCustomTemplate?: string;
  /** Precarga varias plantillas ad-hoc (para escenarios de paginación). */
  seedCustomTemplates?: string[];
}

export function bodyRecord(body: unknown): Record<string, unknown> {
  return body && typeof body === 'object' ? (body as Record<string, unknown>) : {};
}

/** Mock con estado: guardar/restaurar/reset mutan detalle, versiones y lista. */
export function setupFetch(options: MockOptions = {}) {
  const summaries: Record<string, TemplateSummary> = {};
  const details: Record<string, TemplateDetail> = {};
  const versions: Record<string, TemplateVersion[]> = {};

  const DETAIL_SELECTABLE = new Set(['detail.html', 'podcast.html', 'post.html', 'show.html']);
  const SERIES_SELECTABLE = new Set(['series.html']);
  for (const name of TEMPLATE_NAMES) {
    const modified = name === 'base.html';
    summaries[name] = {
      name,
      modified,
      version: modified ? 2 : null,
      updated_at: modified ? '2026-12-12T10:00:00Z' : null,
      is_default: true,
      is_custom: false,
      selectable: DETAIL_SELECTABLE.has(name),
      selectable_series: SERIES_SELECTABLE.has(name),
    };
    details[name] = {
      name,
      source: modified ? BASE_V2 : `SOURCE:${name}`,
      embedded_source: name === 'base.html' ? BASE_EMBEDDED : `ORIGINAL:${name}`,
      version: modified ? 2 : null,
      modified,
      updated_at: modified ? '2026-12-12T10:00:00Z' : null,
      is_default: true,
      is_custom: false,
      selectable: DETAIL_SELECTABLE.has(name),
      selectable_series: SERIES_SELECTABLE.has(name),
    };
    versions[name] = modified
      ? [
          {
            version: 2,
            note: 'segunda versión',
            created_at: '2026-12-12T10:00:00Z',
            source: BASE_V2,
          },
          {
            version: 1,
            note: 'primera versión',
            created_at: '2026-12-11T09:00:00Z',
            source: 'BASE_V1',
          },
        ]
      : [];
  }

  const seedCustomNames = [
    ...(options.seedCustomTemplate ? [options.seedCustomTemplate] : []),
    ...(options.seedCustomTemplates ?? []),
  ];
  for (const name of seedCustomNames) {
    summaries[name] = {
      name,
      modified: true,
      version: 1,
      updated_at: '2026-12-13T09:00:00Z',
      is_default: false,
      is_custom: true,
      selectable: true,
      selectable_series: true,
    };
    details[name] = {
      name,
      source: `SOURCE:${name}`,
      embedded_source: '',
      version: 1,
      modified: true,
      updated_at: '2026-12-13T09:00:00Z',
      is_default: false,
      is_custom: true,
      selectable: true,
      selectable_series: true,
    };
    versions[name] = [
      {
        version: 1,
        note: 'creación',
        created_at: '2026-12-13T09:00:00Z',
        source: `SOURCE:${name}`,
      },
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
            is_default: summary.is_default,
            is_custom: summary.is_custom,
            selectable: summary.selectable,
          }
        : summary;

    if (method === 'GET' && (url === '/api/admin/templates' || url.startsWith('/api/admin/templates?'))) {
      // Forma paginada real: {items,total,limit,offset} con eco de los
      // valores efectivos. Igual que el backend: sin limit (o <= 0) el
      // limit efectivo es 20 — no devuelve todo — y offset negativo → 0.
      // Quien necesite todas las plantillas debe pedir un limit amplio.
      const query = new URLSearchParams(url.split('?')[1] ?? '');
      const all = Object.values(summaries);
      const total = all.length;
      const parsedLimit = query.get('limit') !== null ? Number(query.get('limit')) : null;
      const parsedOffset = query.get('offset') !== null ? Number(query.get('offset')) : null;
      const limit =
        parsedLimit !== null && Number.isFinite(parsedLimit) && parsedLimit > 0 ? parsedLimit : 20;
      const offset =
        parsedOffset !== null && Number.isFinite(parsedOffset) ? Math.max(0, parsedOffset) : 0;
      const page = all.slice(offset, offset + limit).map((summary) => wireSummary(summary));
      return jsonResponse({ items: page, total, limit, offset });
    }
    if (url === '/api/admin/templates' && method === 'POST') {
      const name = typeof record.name === 'string' ? record.name : '';
      const source = typeof record.source === 'string' ? record.source : '';
      if (options.failCreate) {
        return jsonResponse({ error: 'error del servidor al crear la plantilla' }, 400);
      }
      if (!/^[a-z0-9]+(?:[-_][a-z0-9]+)*\.html$/.test(name) || name.length > 80) {
        return jsonResponse({ error: 'nombre de plantilla no válido' }, 400);
      }
      if (summaries[name]) {
        return jsonResponse({ error: 'ya existe una plantilla con ese nombre' }, 409);
      }
      summaries[name] = {
        name,
        modified: source !== '',
        version: 1,
        updated_at: '2026-12-13T12:00:00Z',
        is_default: false,
        is_custom: true,
        selectable: true,
        selectable_series: true,
      };
      details[name] = {
        name,
        source,
        embedded_source: '',
        version: 1,
        modified: source !== '',
        updated_at: '2026-12-13T12:00:00Z',
        is_default: false,
        is_custom: true,
        selectable: true,
        selectable_series: true,
      };
      versions[name] = [
        {
          version: 1,
          note: typeof record.note === 'string' ? record.note : null,
          created_at: '2026-12-13T12:00:00Z',
          source,
        },
      ];
      // Forma REAL del backend: 201 con TemplateVersion (template_name,
      // sin `name` ni detalle). El frontend no debe depender de este cuerpo.
      return jsonResponse(
        {
          id: 1,
          template_name: name,
          version: 1,
          source,
          note: typeof record.note === 'string' ? record.note : null,
          created_by: null,
          created_at: '2026-12-13T12:00:00Z',
        },
        201,
      );
    }
    if (detailMatch && method === 'DELETE') {
      const name = decodeURIComponent(detailMatch[1] ?? '');
      const summary = summaries[name];
      if (!summary) return jsonResponse({ error: 'no encontrado' }, 404);
      if (summary.is_default) {
        return jsonResponse({ error: 'no se puede borrar una plantilla por defecto' }, 403);
      }
      delete summaries[name];
      delete details[name];
      delete versions[name];
      return jsonResponse({}, 200);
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
      summaries[name] = {
        ...summaries[name],
        version: nextVersion,
        modified: detail.modified,
        updated_at: detail.updated_at,
      };
      versions[name] = [
        {
          version: nextVersion,
          note: `restore v${target.version}`,
          created_at: detail.updated_at,
          source: detail.source,
        },
        ...(versions[name] ?? []),
      ];
      return jsonResponse(detail);
    }
    if (resetMatch && method === 'POST') {
      const name = decodeURIComponent(resetMatch[1] ?? '');
      const detail = details[name];
      if (!detail) return jsonResponse({ error: 'no encontrado' }, 404);
      if (detail.is_custom) {
        return jsonResponse({ error: 'sin original embebido' }, 400);
      }
      const nextVersion = (detail.version ?? 0) + 1;
      detail.source = detail.embedded_source;
      detail.version = nextVersion;
      detail.modified = false;
      detail.updated_at = '2026-12-13T11:00:00Z';
      summaries[name] = {
        ...summaries[name],
        version: nextVersion,
        modified: false,
        updated_at: detail.updated_at,
      };
      versions[name] = [
        {
          version: nextVersion,
          note: 'reset al original',
          created_at: detail.updated_at,
          source: detail.source,
        },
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
      return details[name]
        ? jsonResponse(details[name])
        : jsonResponse({ error: 'no encontrado' }, 404);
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
      summaries[name] = {
        ...summaries[name],
        version: nextVersion,
        modified: detail.modified,
        updated_at: detail.updated_at,
      };
      versions[name] = [
        {
          version: nextVersion,
          note: typeof record.note === 'string' ? record.note : null,
          created_at: detail.updated_at,
          source: detail.source,
        },
        ...(versions[name] ?? []),
      ];
      return jsonResponse(detail);
    }
    return jsonResponse({ error: 'ruta no mockeada' }, 404);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}
