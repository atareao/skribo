import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import Media from './Media';
import type { MediaFile } from '../types/content';

const mocks = vi.hoisted(() => ({
  listMedia: vi.fn(),
  uploadMedia: vi.fn(),
  updateMedia: vi.fn(),
  deleteMedia: vi.fn(),
}));

vi.mock('../api/client', () => ({
  listMedia: mocks.listMedia,
  uploadMedia: mocks.uploadMedia,
  updateMedia: mocks.updateMedia,
  deleteMedia: mocks.deleteMedia,
}));

function makeMedia(overrides: Partial<MediaFile> = {}): MediaFile {
  return {
    id: 'id-1',
    filename: '2026/12/abc.png',
    original_name: 'foto.png',
    mime_type: 'image/png',
    size_bytes: 2048,
    width: 800,
    height: 600,
    alt_text: 'Alt previo',
    caption: 'Pie previo',
    post_id: null,
    sha256: 'deadbeef',
    variants: [
      { width: 1280, height: 960, path: '2026/12/abc-1280.webp', url: '/media/2026/12/abc-1280.webp', size_bytes: 5000 },
      { width: 320, height: 240, path: '2026/12/abc-320.webp', url: '/media/2026/12/abc-320.webp', size_bytes: 1000 },
      { width: 768, height: 576, path: '2026/12/abc-768.webp', url: '/media/2026/12/abc-768.webp', size_bytes: 3000 },
    ],
    url: '/media/2026/12/abc.png',
    created_at: '2026-12-12T10:00:00Z',
    updated_at: '2026-12-12T10:00:00Z',
    ...overrides,
  };
}

function listResponse(items: MediaFile[], overrides: { total?: number; limit?: number; offset?: number } = {}) {
  return {
    items,
    total: overrides.total ?? items.length,
    limit: overrides.limit ?? 12,
    offset: overrides.offset ?? 0,
  };
}

beforeEach(() => {
  vi.clearAllMocks();
  mocks.listMedia.mockResolvedValue(listResponse([makeMedia()]));
  mocks.uploadMedia.mockResolvedValue(makeMedia({ id: 'id-2', original_name: 'foto-subida.png' }));
  mocks.updateMedia.mockResolvedValue(makeMedia({ alt_text: 'Nuevo alt', caption: 'Nuevo pie' }));
  mocks.deleteMedia.mockResolvedValue(undefined);
});

afterEach(() => {
  vi.clearAllMocks();
});

describe('Media: biblioteca de medios', () => {
  it('renderiza la rejilla con miniatura (variante menor), nombre, tipo y tamaño', async () => {
    const pdf = makeMedia({
      id: 'id-pdf',
      filename: '2026/12/informe.pdf',
      original_name: 'informe.pdf',
      mime_type: 'application/pdf',
      size_bytes: 10240,
      width: null,
      height: null,
      alt_text: null,
      caption: null,
      variants: [],
      url: '/media/2026/12/informe.pdf',
    });
    mocks.listMedia.mockResolvedValue(listResponse([makeMedia(), pdf], { total: 2 }));

    render(<Media />);

    expect(await screen.findByText('foto.png')).toBeInTheDocument();
    expect(screen.getByText('informe.pdf')).toBeInTheDocument();

    const img = screen.getByRole('img', { name: 'Alt previo' });
    expect(img).toHaveAttribute('src', '/media/2026/12/abc-320.webp');

    expect(screen.getByText(/image\/png/)).toBeInTheDocument();
    expect(screen.getByText(/2\.0 KB/)).toBeInTheDocument();
    expect(screen.getByText(/application\/pdf/)).toBeInTheDocument();

    expect(mocks.listMedia).toHaveBeenCalledWith({ limit: 12, offset: 0 });
  });

  it('muestra el estado vacío cuando no hay ficheros', async () => {
    mocks.listMedia.mockResolvedValue(listResponse([]));

    render(<Media />);

    expect(await screen.findByText('No hay ficheros en la biblioteca')).toBeInTheDocument();
  });

  it('sube un fichero con Upload y refresca la rejilla al terminar', async () => {
    const user = userEvent.setup();
    mocks.listMedia
      .mockResolvedValueOnce(listResponse([]))
      .mockResolvedValue(listResponse([makeMedia({ id: 'id-2', original_name: 'foto-subida.png' })]));

    const { container } = render(<Media />);
    expect(await screen.findByText('No hay ficheros en la biblioteca')).toBeInTheDocument();

    const input = container.querySelector('input[type="file"]');
    expect(input).not.toBeNull();
    const file = new File(['contenido'], 'nueva.png', { type: 'image/png' });
    await user.upload(input as HTMLInputElement, file);

    await waitFor(() => {
      expect(mocks.uploadMedia).toHaveBeenCalledTimes(1);
    });
    const uploaded = mocks.uploadMedia.mock.calls[0]?.[0] as File;
    expect(uploaded.name).toBe('nueva.png');

    // Al terminar, la rejilla se refresca y muestra el fichero subido.
    expect(await screen.findByText('foto-subida.png')).toBeInTheDocument();
    expect(mocks.listMedia.mock.calls.length).toBeGreaterThan(1);
  });

  it('edita alt_text y caption desde el modal y refresca la lista', async () => {
    const user = userEvent.setup();
    render(<Media />);

    await user.click(await screen.findByRole('button', { name: /Editar foto\.png/ }));

    const altInput = await screen.findByLabelText('Texto alternativo');
    const captionInput = await screen.findByLabelText('Pie de foto');
    expect(altInput).toHaveValue('Alt previo');
    expect(captionInput).toHaveValue('Pie previo');

    await user.clear(altInput);
    await user.type(altInput, 'Nuevo alt');
    await user.clear(captionInput);
    await user.type(captionInput, 'Nuevo pie');
    await user.click(screen.getByRole('button', { name: /Guardar/ }));

    await waitFor(() => {
      expect(mocks.updateMedia).toHaveBeenCalledWith('id-1', {
        alt_text: 'Nuevo alt',
        caption: 'Nuevo pie',
      });
    });

    await waitFor(() => {
      expect(screen.queryByLabelText('Texto alternativo')).not.toBeInTheDocument();
    });
    expect(mocks.listMedia.mock.calls.length).toBeGreaterThan(1);
  });

  it('borra un fichero tras confirmar en el Popconfirm', async () => {
    const user = userEvent.setup();
    mocks.listMedia
      .mockResolvedValueOnce(listResponse([makeMedia()]))
      .mockResolvedValue(listResponse([]));

    render(<Media />);
    await user.click(await screen.findByRole('button', { name: /Borrar foto\.png/ }));

    expect(await screen.findByText('¿Borrar este fichero?')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Borrar' }));

    await waitFor(() => {
      expect(mocks.deleteMedia).toHaveBeenCalledWith('id-1');
    });
    expect(await screen.findByText('No hay ficheros en la biblioteca')).toBeInTheDocument();
  });

  it('copia la URL del original al portapapeles', async () => {
    const user = userEvent.setup();
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: { writeText },
    });

    render(<Media />);
    await user.click(await screen.findByRole('button', { name: /Copiar URL de foto\.png/ }));

    await waitFor(() => {
      expect(writeText).toHaveBeenCalledTimes(1);
    });
    const copied = writeText.mock.calls[0]?.[0] as string;
    expect(copied).toContain('/media/2026/12/abc.png');
    expect(await screen.findByText(/URL copiada/)).toBeInTheDocument();
  });

  it('muestra el error del backend y mantiene los controles ante un fallo de carga', async () => {
    mocks.listMedia.mockRejectedValue(new Error(JSON.stringify({ error: 'boom interno' })));

    render(<Media />);

    expect(await screen.findByText('boom interno')).toBeInTheDocument();
    expect(screen.getByText(/Arrastra un fichero/)).toBeInTheDocument();
  });

  it('muestra el error de una subida rechazada con 400 y no refresca como éxito', async () => {
    const user = userEvent.setup();
    mocks.uploadMedia.mockRejectedValue(
      new Error(JSON.stringify({ error: 'Tipo de fichero no soportado' })),
    );

    const { container } = render(<Media />);
    expect(await screen.findByText('foto.png')).toBeInTheDocument();
    const callsAfterLoad = mocks.listMedia.mock.calls.length;

    const input = container.querySelector('input[type="file"]');
    expect(input).not.toBeNull();
    await user.upload(
      input as HTMLInputElement,
      new File(['contenido'], 'mal.png', { type: 'image/png' }),
    );

    expect(await screen.findByText('Tipo de fichero no soportado')).toBeInTheDocument();
    expect(screen.queryByText(/Fichero subido correctamente/)).not.toBeInTheDocument();
    expect(mocks.listMedia.mock.calls.length).toBe(callsAfterLoad);
  });

  it('muestra el error de una subida rechazada con 413 y no refresca como éxito', async () => {
    const user = userEvent.setup();
    mocks.uploadMedia.mockRejectedValue(
      new Error(JSON.stringify({ error: 'Fichero demasiado grande' })),
    );

    const { container } = render(<Media />);
    expect(await screen.findByText('foto.png')).toBeInTheDocument();
    const callsAfterLoad = mocks.listMedia.mock.calls.length;

    const input = container.querySelector('input[type="file"]');
    expect(input).not.toBeNull();
    await user.upload(
      input as HTMLInputElement,
      new File(['contenido'], 'grande.png', { type: 'image/png' }),
    );

    expect(await screen.findByText('Fichero demasiado grande')).toBeInTheDocument();
    expect(screen.queryByText(/Fichero subido correctamente/)).not.toBeInTheDocument();
    expect(mocks.listMedia.mock.calls.length).toBe(callsAfterLoad);
  });

  it('muestra un skeleton accesible mientras carga', () => {
    mocks.listMedia.mockReturnValue(new Promise(() => {}));
    render(<Media />);
    expect(screen.getByRole('status', { name: /cargando medios/i })).toBeInTheDocument();
  });
});
