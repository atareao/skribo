import { afterEach, describe, expect, it, vi } from 'vitest';
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { QueryClient, QueryClientProvider } from '@tanstack/react-query';
import Settings from './Settings.tsx';
import { renderWithProviders } from '../test/renderWithProviders.tsx';
import { MASKED_SECRET, type SettingsResponse } from '../types/content.ts';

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
      { key: 'general.site_title', value: 'Mi blog', is_secret: false, category: 'general' },
    ],
    mail: [
      { key: 'mail.api_url', value: 'https://apimail.example.com', is_secret: false, category: 'mail' },
      {
        key: 'mail.api_key',
        is_secret: true,
        category: 'mail',
        has_value: true,
        masked: MASKED_SECRET,
      },
    ],
  },
};

function renderPage() {
  const queryClient = new QueryClient({
    defaultOptions: { queries: { retry: false }, mutations: { retry: false } },
  });
  return renderWithProviders(
    <QueryClientProvider client={queryClient}>
      <Settings />
    </QueryClientProvider>,
  );
}

describe('Página Settings (/admin/settings)', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('monta SettingsForm con las secciones del contrato', async () => {
    vi.stubGlobal(
      'fetch',
      vi.fn(async () => jsonResponse(200, fixture)),
    );
    renderPage();

    expect(await screen.findByRole('tab', { name: /sitio/i })).toBeInTheDocument();
    expect(screen.getByRole('tab', { name: /integraciones/i })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /guardar/i })).toBeInTheDocument();
  });

  it('guarda sin enviar la máscara del secreto no tocado', async () => {
    const user = userEvent.setup();
    const fetchMock = vi.fn(async (_input: RequestInfo, init?: RequestInit) => {
      if (init?.method === 'PUT') return jsonResponse(200, { ok: true });
      return jsonResponse(200, fixture);
    });
    vi.stubGlobal('fetch', fetchMock);
    renderPage();

    await screen.findByRole('tab', { name: /sitio/i });
    await user.click(screen.getByRole('button', { name: /guardar/i }));
    expect(await screen.findByText('Ajustes guardados')).toBeInTheDocument();

    const put = fetchMock.mock.calls.find((call) => call[1]?.method === 'PUT');
    const body = JSON.parse(put?.[1]?.body as string) as Record<string, string>;
    expect(body['general.site_title']).toBe('Mi blog');
    expect(body).not.toHaveProperty('mail.api_key');
  });
});
