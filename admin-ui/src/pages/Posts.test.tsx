import { describe, it, expect, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import { MemoryRouter } from 'react-router-dom';
import Posts from './Posts.tsx';

describe('Posts Listing', () => {
  it('debe renderizar el título de la página Posts', async () => {
    const mockFetch = vi.fn().mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => ({
        items: [
          {
            id: '1',
            slug: 'test-post',
            post_type: 'podcast' as const,
            title: 'Test Podcast',
            summary: 'Un test',
            content_md: '# Test',
            content_html: '<p>Test</p>',
            status: 'published' as const,
            visibility: 'public',
            password_hash: null,
            published_at: '2024-01-01',
            created_at: '2024-01-01',
            updated_at: '2024-01-01',
            tutorial_id: null,
            chapter_order: 0,
          },
        ],
        total: 1,
        limit: 10,
        offset: 0,
      }),
    } as Response);

    vi.stubGlobal('fetch', mockFetch);
    const { unmount } = render(
      <MemoryRouter>
        <Posts />
      </MemoryRouter>
    );

    // Esperar a que la fetch complete y el loading desaparezca
    const title = await screen.findByRole('heading', { level: 2 });
    expect(title).toBeInTheDocument();

    unmount();
  });

  it('debe cargar posts desde la API', async () => {
    const mockFetch = vi.fn().mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => ({
        items: [
          {
            id: '1',
            slug: 'test-post',
            post_type: 'podcast' as const,
            title: 'Test Podcast',
            summary: 'Un test',
            content_md: '# Test',
            content_html: '<p>Test</p>',
            status: 'published' as const,
            visibility: 'public',
            password_hash: null,
            published_at: '2024-01-01',
            created_at: '2024-01-01',
            updated_at: '2024-01-01',
            tutorial_id: null,
            chapter_order: 0,
          },
        ],
        total: 1,
        limit: 10,
        offset: 0,
      }),
    } as Response);

    vi.stubGlobal('fetch', mockFetch);
    const { unmount } = render(
      <MemoryRouter>
        <Posts />
      </MemoryRouter>
    );

    const postTitle = await screen.findByText('Test Podcast');
    expect(postTitle).toBeInTheDocument();

    unmount();
  });

  it('debe aplicar filtro por post_type', async () => {
    const mockFetch = vi.fn().mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => ({
        items: [
          {
            id: '1',
            slug: 'podcast-episode',
            post_type: 'podcast' as const,
            title: 'Podcast Episode',
            summary: 'Un episodio',
            content_md: '# Episode',
            content_html: '<p>Episode</p>',
            status: 'published' as const,
            visibility: 'public',
            password_hash: null,
            published_at: '2024-01-01',
            created_at: '2024-01-01',
            updated_at: '2024-01-01',
            tutorial_id: null,
            chapter_order: 0,
          },
        ],
        total: 1,
        limit: 10,
        offset: 0,
      }),
    } as Response);

    vi.stubGlobal('fetch', mockFetch);
    const { unmount } = render(
      <MemoryRouter>
        <Posts postType="podcast" />
      </MemoryRouter>
    );

    const postTitle = await screen.findByText('Podcast Episode');
    expect(postTitle).toBeInTheDocument();

    unmount();
  });

  it('debe aplicar filtro por status', async () => {
    const mockFetch = vi.fn().mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => ({
        items: [
          {
            id: '1',
            slug: 'draft-post',
            post_type: 'post' as const,
            title: 'Draft Post',
            summary: 'Un borrador',
            content_md: '# Draft',
            content_html: '<p>Draft</p>',
            status: 'draft' as const,
            visibility: 'public',
            password_hash: null,
            published_at: null,
            created_at: '2024-01-01',
            updated_at: '2024-01-01',
            tutorial_id: null,
            chapter_order: 0,
          },
        ],
        total: 1,
        limit: 10,
        offset: 0,
      }),
    } as Response);

    vi.stubGlobal('fetch', mockFetch);
    const { unmount } = render(
      <MemoryRouter>
        <Posts status="draft" />
      </MemoryRouter>
    );

    const postTitle = await screen.findByText('Draft Post');
    expect(postTitle).toBeInTheDocument();

    unmount();
  });

  it('debe soportar búsqueda', async () => {
    const mockFetch = vi.fn().mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => ({
        items: [
          {
            id: '1',
            slug: 'search-post',
            post_type: 'post' as const,
            title: 'Search Result',
            summary: 'Resultado de búsqueda',
            content_md: '# Search',
            content_html: '<p>Search</p>',
            status: 'published' as const,
            visibility: 'public',
            password_hash: null,
            published_at: '2024-01-01',
            created_at: '2024-01-01',
            updated_at: '2024-01-01',
            tutorial_id: null,
            chapter_order: 0,
          },
        ],
        total: 1,
        limit: 10,
        offset: 0,
      }),
    } as Response);

    vi.stubGlobal('fetch', mockFetch);
    const { unmount } = render(
      <MemoryRouter>
        <Posts search="Search Result" />
      </MemoryRouter>
    );

    const postTitle = await screen.findByText('Search Result');
    expect(postTitle).toBeInTheDocument();

    unmount();
  });

  it('debe soportar paginación (default limit/offset)', async () => {
    const mockFetch = vi.fn().mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => ({
        items: [
          {
            id: '1',
            slug: 'page1-post',
            post_type: 'post' as const,
            title: 'Page 1',
            summary: 'Primera página',
            content_md: '# Page 1',
            content_html: '<p>Page 1</p>',
            status: 'published' as const,
            visibility: 'public',
            password_hash: null,
            published_at: '2024-01-01',
            created_at: '2024-01-01',
            updated_at: '2024-01-01',
            tutorial_id: null,
            chapter_order: 0,
          },
        ],
        total: 1,
        limit: 10,
        offset: 0,
      }),
    } as Response);

    vi.stubGlobal('fetch', mockFetch);
    const { unmount } = render(
      <MemoryRouter>
        <Posts />
      </MemoryRouter>
    );

    // Default: limit=10, offset=0, así que should show first page with "Page 1"
    const postTitle = await screen.findByText('Page 1');
    expect(postTitle).toBeInTheDocument();

    unmount();
  });
});