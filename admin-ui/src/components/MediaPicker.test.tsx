import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import MediaPicker from './MediaPicker';
import type { MediaFile } from '../types/content';

const mocks = vi.hoisted(() => ({
  listMedia: vi.fn(),
  uploadMedia: vi.fn(),
}));

vi.mock('../api/client', () => ({
  listMedia: mocks.listMedia,
  uploadMedia: mocks.uploadMedia,
}));

function makeMedia(overrides: Partial<MediaFile> = {}): MediaFile {
  return {
    id: 'm1',
    filename: '2026/12/foto.png',
    original_name: 'foto.png',
    mime_type: 'image/png',
    size_bytes: 2048,
    width: 800,
    height: 600,
    alt_text: 'Alt foto',
    caption: null,
    post_id: null,
    sha256: 'deadbeef',
    variants: [
      { width: 320, height: 240, path: '2026/12/foto-320.webp', url: '/media/2026/12/foto-320.webp', size_bytes: 1000 },
    ],
    url: '/media/2026/12/foto.png',
    created_at: '2026-12-12T10:00:00Z',
    updated_at: '2026-12-12T10:00:00Z',
    ...overrides,
  };
}

describe('MediaPicker', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    mocks.listMedia.mockResolvedValue({
      items: [
        makeMedia(),
        makeMedia({ id: 'm2', original_name: 'otra.jpg', alt_text: 'Otra', url: '/media/2026/12/otra.jpg' }),
      ],
      total: 2,
      limit: 8,
      offset: 0,
    });
    mocks.uploadMedia.mockResolvedValue(makeMedia({ id: 'm3', original_name: 'subida.png' }));
  });

  afterEach(() => {
    vi.clearAllMocks();
  });

  it('lista medios y selecciona uno llamando a onSelect', async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    const onCancel = vi.fn();

    render(<MediaPicker open={true} onCancel={onCancel} onSelect={onSelect} />);

    expect(await screen.findByText('foto.png')).toBeInTheDocument();
    expect(screen.getByText('otra.jpg')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: /Seleccionar foto\.png/i }));

    expect(onSelect).toHaveBeenCalledTimes(1);
    const selected = onSelect.mock.calls[0]?.[0] as MediaFile;
    expect(selected.id).toBe('m1');
    expect(selected.url).toBe('/media/2026/12/foto.png');
    expect(onCancel).not.toHaveBeenCalled();
  });

  it('no carga cuando está cerrado', () => {
    render(<MediaPicker open={false} onCancel={vi.fn()} onSelect={vi.fn()} />);
    expect(mocks.listMedia).not.toHaveBeenCalled();
  });

  it('carga una sola vez al abrir (sin fetch duplicado)', async () => {
    render(<MediaPicker open={true} onCancel={vi.fn()} onSelect={vi.fn()} />);

    expect(await screen.findByText('foto.png')).toBeInTheDocument();
    expect(mocks.listMedia).toHaveBeenCalledTimes(1);
  });

  it('muestra el error cuando falla la carga', async () => {
    mocks.listMedia.mockRejectedValue(
      new Error(JSON.stringify({ error: 'boom al cargar medios' })),
    );

    render(<MediaPicker open={true} onCancel={vi.fn()} onSelect={vi.fn()} />);

    expect(await screen.findByText('boom al cargar medios')).toBeInTheDocument();
  });

  it('muestra el error cuando falla la subida y no recarga como éxito', async () => {
    const user = userEvent.setup();
    mocks.uploadMedia.mockRejectedValue(
      new Error(JSON.stringify({ error: 'Fichero demasiado grande' })),
    );

    render(<MediaPicker open={true} onCancel={vi.fn()} onSelect={vi.fn()} />);
    expect(await screen.findByText('foto.png')).toBeInTheDocument();

    const input = document.querySelector('input[type="file"]');
    expect(input).not.toBeNull();
    await user.upload(
      input as HTMLInputElement,
      new File(['contenido'], 'grande.png', { type: 'image/png' }),
    );

    expect(await screen.findByText('Fichero demasiado grande')).toBeInTheDocument();
    expect(screen.queryByText(/Fichero subido correctamente/)).not.toBeInTheDocument();
    expect(mocks.listMedia).toHaveBeenCalledTimes(1);
  });

  it('copia la URL de un medio desde el selector', async () => {
    const user = userEvent.setup();
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText },
    });

    render(<MediaPicker open={true} onCancel={vi.fn()} onSelect={vi.fn()} />);
    await user.click(await screen.findByRole('button', { name: /Copiar URL de foto\.png/ }));

    await waitFor(() => {
      expect(writeText).toHaveBeenCalledTimes(1);
    });
    const copied = writeText.mock.calls[0]?.[0] as string;
    expect(copied).toContain('/media/2026/12/foto.png');
  });
});
