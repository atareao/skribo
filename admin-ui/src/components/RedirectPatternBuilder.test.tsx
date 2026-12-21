import { describe, expect, it, vi } from 'vitest';
import { useState } from 'react';
import { fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import RedirectPatternBuilder from './RedirectPatternBuilder';

function Harness({
  initial = '',
  matchPrefix,
  sampleToPath,
  onChange,
}: {
  initial?: string;
  matchPrefix?: string;
  sampleToPath?: string;
  onChange?: (pattern: string) => void;
}) {
  const [value, setValue] = useState(initial);
  return (
    <RedirectPatternBuilder
      value={value}
      matchPrefix={matchPrefix}
      sampleToPath={sampleToPath}
      onChange={(next) => {
        setValue(next);
        onChange?.(next);
      }}
    />
  );
}

describe('RedirectPatternBuilder', () => {
  it('inserta tokens con un clic y evita duplicados', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness onChange={onChange} />);

    await user.click(screen.getByLabelText('Insertar token {series_slug}'));
    await user.click(screen.getByLabelText('Insertar token {series_slug}'));

    expect(onChange).toHaveBeenLastCalledWith('{series_slug}');
    expect(screen.getByLabelText('Patrón de redirección')).toHaveValue('{series_slug}');
  });

  it('edita el patrón manualmente y actualiza la previsualización en vivo', () => {
    render(<Harness matchPrefix="/podcast/atareao/" sampleToPath="/blog/{slug}/" />);

    fireEvent.change(screen.getByLabelText('Patrón de redirección'), {
      target: { value: 'episodio/{number}' },
    });

    // Resolución con los valores de ejemplo por defecto.
    expect(screen.getByText('/podcast/atareao/episodio/42')).toBeInTheDocument();
    expect(screen.getByText('/blog/episodio-42-docker/')).toBeInTheDocument();
  });

  it('al cambiar un valor de ejemplo se resuelve con el nuevo valor', async () => {
    const user = userEvent.setup();
    render(<Harness initial="episodio/{number}" />);

    const sample = screen.getByLabelText('Valor de ejemplo para Número');
    await user.clear(sample);
    await user.type(sample, '7');

    expect(screen.getAllByText('episodio/7').length).toBeGreaterThan(0);
  });

  it('avisa de tokens sin valor de ejemplo', async () => {
    const user = userEvent.setup();
    render(<Harness initial="{slug}" />);

    const sample = screen.getByLabelText('Valor de ejemplo para Slug');
    await user.clear(sample);

    expect(
      await screen.findByText('Tokens sin valor de ejemplo: {slug}'),
    ).toBeInTheDocument();
  });

  it('muestra "(vacío)" cuando no hay patrón', () => {
    render(<Harness />);
    expect(screen.getAllByText('(vacío)').length).toBeGreaterThan(0);
  });
});
