import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import { createMemoryRouter, RouterProvider } from 'react-router-dom';
import { CommentsDashboard } from './CommentsDashboard';
import { renderWithProviders } from '../test/renderWithProviders';
import type { Comment } from '../types/content';

function makeComment(overrides: Partial<Comment> = {}): Comment {
  return {
    id: 1,
    episode_id: 10,
    page_id: null,
    parent_id: null,
    author_name: 'Ana Pérez',
    author_email: 'ana@example.com',
    author_url: null,
    content_md: 'Muy buen episodio, gracias.',
    content_html: '<p>Muy buen episodio, gracias.</p>',
    status: 'pending',
    created_at: '2026-01-01 10:00:00',
    updated_at: '2026-01-01 10:00:00',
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

type Call = { url: string; method: string; body?: string };

function setupFetch(opts: { comments?: Comment[]; failList?: boolean } = {}) {
  const comments = opts.comments ?? [makeComment()];
  const calls: Call[] = [];
  const fetchMock = vi.fn(async (input: RequestInfo, init?: RequestInit) => {
    const url = String(input);
    const method = init?.method ?? 'GET';
    calls.push({ url, method, body: typeof init?.body === 'string' ? init.body : undefined });

    if (method === 'GET' && url.startsWith('/api/admin/comments')) {
      if (opts.failList) {
        return jsonResponse({ error: 'boom' }, 500);
      }
      const parsed = new URL(url, 'http://localhost');
      const status = parsed.searchParams.get('status');
      const items = status ? comments.filter((c) => c.status === status) : comments;
      return jsonResponse({ items, total: items.length, page: 1, per_page: 50 });
    }

    const actionMatch = url.match(/^\/api\/admin\/comments\/(\d+)\/(approve|spam|reply)$/);
    if (method === 'POST' && actionMatch) {
      const id = Number(actionMatch[1]);
      const action = actionMatch[2];
      const base = comments.find((c) => c.id === id) ?? makeComment({ id });
      if (action === 'approve') {
        return jsonResponse({ ...base, status: 'approved' });
      }
      if (action === 'spam') {
        return jsonResponse({ ...base, status: 'spam' });
      }
      return jsonResponse(
        {
          ...makeComment({ id: 999, parent_id: id, author_name: 'Admin', status: 'approved' }),
        },
        201,
      );
    }

    if (method === 'DELETE' && /^\/api\/admin\/comments\/\d+$/.test(url)) {
      return jsonResponse({});
    }

    return jsonResponse({ error: 'not found' }, 404);
  });
  vi.stubGlobal('fetch', fetchMock);
  return { calls, fetchMock };
}

function renderDashboard() {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  const router = createMemoryRouter([{ path: '/admin/comments', element: <CommentsDashboard /> }], {
    initialEntries: ['/admin/comments'],
  });
  const utils = renderWithProviders(
    <QueryClientProvider client={queryClient}>
      <RouterProvider router={router} />
    </QueryClientProvider>,
  );
  return { ...utils, router };
}

beforeEach(() => {
  vi.clearAllMocks();
});

afterEach(() => {
  vi.unstubAllGlobals();
  vi.clearAllMocks();
});

describe('CommentsDashboard: listado de comentarios', () => {
  it('muestra el skeleton de carga y luego lista los comentarios con su estado', async () => {
    const { calls } = setupFetch();
    renderDashboard();

    expect(screen.getByLabelText('Cargando comentarios')).toBeInTheDocument();

    expect(await screen.findByText('Ana Pérez')).toBeInTheDocument();
    expect(screen.getByText('Muy buen episodio, gracias.')).toBeInTheDocument();
    expect(screen.getByText('Pendiente')).toBeInTheDocument();
    expect(screen.queryByLabelText('Cargando comentarios')).not.toBeInTheDocument();

    const listCall = calls.find((c) => c.method === 'GET' && c.url.startsWith('/api/admin/comments'));
    const params = new URL(listCall?.url ?? '', 'http://localhost').searchParams;
    expect(params.get('page')).toBe('1');
    expect(params.get('per_page')).toBe('50');
    expect(params.has('limit')).toBe(false);
    expect(params.has('offset')).toBe(false);
  });

  it('muestra el estado vacío cuando no hay comentarios', async () => {
    setupFetch({ comments: [] });
    renderDashboard();

    expect(await screen.findByText('No hay comentarios')).toBeInTheDocument();
  });

  it('muestra el error de carga', async () => {
    setupFetch({ failList: true });
    renderDashboard();

    expect(await screen.findByText('Error al cargar comentarios')).toBeInTheDocument();
  });

  it('filtra por estado y pide la lista con el parámetro status', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch({
      comments: [
        makeComment({ id: 1, author_name: 'Ana Pérez', status: 'pending' }),
        makeComment({ id: 2, author_name: 'Luis Gómez', status: 'approved' }),
      ],
    });
    renderDashboard();

    await screen.findByText('Ana Pérez');
    expect(screen.getByText('Luis Gómez')).toBeInTheDocument();

    await user.click(screen.getByText('Pendientes'));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'GET' && c.url.includes('status=pending')),
      ).toBe(true);
    });
    await waitFor(() => {
      expect(screen.queryByText('Luis Gómez')).not.toBeInTheDocument();
    });
    expect(screen.getByText('Ana Pérez')).toBeInTheDocument();
  });
});

describe('CommentsDashboard: moderación', () => {
  it('aprueba un comentario, invalida la lista y muestra confirmación', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderDashboard();

    await screen.findByText('Ana Pérez');
    await user.click(screen.getByRole('button', { name: /Aprobar/ }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'POST' && c.url === '/api/admin/comments/1/approve'),
      ).toBe(true);
    });
    expect(await screen.findByText('Comentario aprobado')).toBeInTheDocument();
    await waitFor(() => {
      expect(calls.filter((c) => c.method === 'GET' && c.url.startsWith('/api/admin/comments')).length).toBeGreaterThanOrEqual(2);
    });
  });

  it('marca un comentario como spam', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderDashboard();

    await screen.findByText('Ana Pérez');
    await user.click(screen.getByRole('button', { name: /Spam/ }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'POST' && c.url === '/api/admin/comments/1/spam'),
      ).toBe(true);
    });
    expect(await screen.findByText('Comentario marcado como spam')).toBeInTheDocument();
  });

  it('responde a un comentario con el contenido en Markdown', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderDashboard();

    await screen.findByText('Ana Pérez');
    await user.click(screen.getByRole('button', { name: /Responder/ }));

    const textarea = await screen.findByLabelText('Respuesta a Ana Pérez');
    await user.type(textarea, 'Gracias por la escucha');
    await user.click(screen.getByRole('button', { name: 'Enviar respuesta' }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'POST' && c.url === '/api/admin/comments/1/reply'),
      ).toBe(true);
    });
    const replyCall = calls.find(
      (c) => c.method === 'POST' && c.url === '/api/admin/comments/1/reply',
    );
    expect(JSON.parse(replyCall?.body ?? '{}')).toEqual({ content_md: 'Gracias por la escucha' });
    expect(await screen.findByText('Respuesta enviada')).toBeInTheDocument();
  });

  it('pide confirmación y elimina el comentario con DELETE', async () => {
    const user = userEvent.setup();
    const { calls } = setupFetch();
    renderDashboard();

    await screen.findByText('Ana Pérez');
    await user.click(screen.getByRole('button', { name: /Borrar/ }));

    expect(await screen.findByText('¿Borrar este comentario?')).toBeInTheDocument();
    expect(
      calls.some((c) => c.method === 'DELETE'),
    ).toBe(false);

    const dialog = await screen.findByRole('dialog');
    await user.click(within(dialog).getByRole('button', { name: 'Borrar' }));

    await waitFor(() => {
      expect(
        calls.some((c) => c.method === 'DELETE' && c.url === '/api/admin/comments/1'),
      ).toBe(true);
    });
    expect(await screen.findByText('Comentario borrado')).toBeInTheDocument();
  });
});
