import { describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import SeasonEpisodeTable from './SeasonEpisodeTable';
import type { Episode } from '../types/content';

function makeEpisode(overrides: Partial<Episode> = {}): Episode {
  return {
    id: 1,
    series_id: 10,
    number: 1,
    season: 1,
    slug: 'ep-1',
    title: 'Episodio Uno',
    content_md: '# uno',
    status: 'published',
    sort_order: 1,
    created_at: '2026-01-01T00:00:00Z',
    ...overrides,
  };
}

describe('SeasonEpisodeTable', () => {
  it('muestra un estado vacío si no hay episodios', () => {
    render(<SeasonEpisodeTable episodes={[]} />);
    expect(screen.getByText('No hay episodios')).toBeInTheDocument();
  });

  it('agrupa los episodios en secciones por temporada ordenadas', () => {
    render(
      <SeasonEpisodeTable
        episodes={[
          makeEpisode({ id: 3, season: 2, number: 1, title: 'T2 E1' }),
          makeEpisode({ id: 2, season: 1, number: 2, title: 'T1 E2', sort_order: 2 }),
          makeEpisode({ id: 1, season: 1, number: 1, title: 'T1 E1', sort_order: 1 }),
        ]}
      />,
    );

    expect(screen.getByText('Temporada 1 (2)')).toBeInTheDocument();
    expect(screen.getByText('Temporada 2 (1)')).toBeInTheDocument();
    expect(screen.getByText('T1 E1')).toBeInTheDocument();
    expect(screen.getByText('T2 E1')).toBeInTheDocument();
    // Estado traducido a etiqueta legible
    expect(screen.getAllByText('Publicado').length).toBe(3);
  });

  it('ordena por sort_order dentro de la temporada y llama a onEdit', async () => {
    const user = userEvent.setup();
    const onEdit = vi.fn();
    render(
      <SeasonEpisodeTable
        onEdit={onEdit}
        episodes={[
          makeEpisode({ id: 2, number: 2, title: 'Segundo', sort_order: 2 }),
          makeEpisode({ id: 1, number: 1, title: 'Primero', sort_order: 1 }),
        ]}
      />,
    );

    const rows = screen.getAllByRole('row').slice(1);
    expect(within(rows[0]).getByText('Primero')).toBeInTheDocument();
    expect(within(rows[1]).getByText('Segundo')).toBeInTheDocument();

    await user.click(within(rows[0]).getByRole('button', { name: 'Editar' }));
    expect(onEdit).toHaveBeenCalledWith(1);
  });

  it('muestra asa de arrastre solo si hay reorden y no está deshabilitado', () => {
    const episodes = [makeEpisode({ id: 1 }), makeEpisode({ id: 2, number: 2, sort_order: 2 })];

    const { rerender } = render(
      <SeasonEpisodeTable episodes={episodes} onReorder={vi.fn()} />,
    );
    expect(screen.getAllByLabelText('Arrastrar para reordenar')).toHaveLength(2);

    rerender(
      <SeasonEpisodeTable episodes={episodes} onReorder={vi.fn()} reorderDisabled />,
    );
    expect(screen.queryByLabelText('Arrastrar para reordenar')).not.toBeInTheDocument();
  });
});
