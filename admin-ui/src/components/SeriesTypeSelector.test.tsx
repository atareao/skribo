import { describe, expect, it, vi } from 'vitest';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import SeriesTypeSelector from './SeriesTypeSelector';

describe('SeriesTypeSelector', () => {
  it('muestra las tres opciones de tipo de serie con la actual seleccionada', () => {
    render(<SeriesTypeSelector value="post" onChange={vi.fn()} />);

    expect(screen.getByRole('radio', { name: 'Artículos' })).toBeChecked();
    expect(screen.getByRole('radio', { name: 'Podcast' })).not.toBeChecked();
    expect(screen.getByRole('radio', { name: 'Vídeo' })).not.toBeChecked();
  });

  it('emite el nuevo tipo al seleccionar otra opción', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<SeriesTypeSelector value="post" onChange={onChange} />);

    await user.click(screen.getByText('Podcast'));

    expect(onChange).toHaveBeenCalledWith('podcast');
  });

  it('respeta el estado deshabilitado', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<SeriesTypeSelector value="show" onChange={onChange} disabled />);

    const podcast = screen.getByRole('radio', { name: 'Podcast' });
    expect(podcast).toBeDisabled();
    await user.click(screen.getByText('Podcast'));
    expect(onChange).not.toHaveBeenCalled();
  });
});
