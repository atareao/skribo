import { describe, expect, it, vi } from 'vitest';
import { useState } from 'react';
import { render, screen } from '@testing-library/react';
import { setupUser } from '../test-utils/user';
import MarkdownEditor from './MarkdownEditor';

function Harness({
  initial = '',
  onChange,
}: {
  initial?: string;
  onChange?: (value: string) => void;
}) {
  const [value, setValue] = useState(initial);
  return (
    <MarkdownEditor
      value={value}
      onChange={(next) => {
        setValue(next);
        onChange?.(next);
      }}
      placeholder="Contenido aquí"
    />
  );
}

describe('MarkdownEditor', () => {
  it('muestra textarea con placeholder en Editar y aviso de previsualización vacía en su pestaña', async () => {
    const user = setupUser();
    render(<Harness />);

    const textarea = screen.getByLabelText('Contenido en Markdown');
    expect(textarea).toHaveAttribute('placeholder', 'Contenido aquí');

    await user.click(screen.getByRole('tab', { name: 'Vista previa' }));
    expect(
      await screen.findByText('Escribe contenido para ver la previsualización.'),
    ).toBeInTheDocument();
  });

  it('al escribir emite el valor y la pestaña de previsualización muestra el render seguro', async () => {
    const user = setupUser();
    const onChange = vi.fn();
    render(<Harness onChange={onChange} />);

    await user.type(
      screen.getByLabelText('Contenido en Markdown'),
      '# Título{enter}{enter}- uno{enter}- dos',
    );

    expect(onChange).toHaveBeenCalled();

    await user.click(screen.getByRole('tab', { name: 'Vista previa' }));
    expect(await screen.findByRole('heading', { name: 'Título' })).toBeInTheDocument();
    const items = await screen.findAllByRole('listitem');
    expect(items.map((i) => i.textContent)).toEqual(['uno', 'dos']);
  });

  it('la toolbar aplica negrita sobre la selección sin perder el foco', async () => {
    const user = setupUser();
    const onChange = vi.fn();
    render(<Harness initial="hola mundo" onChange={onChange} />);

    const textarea = screen.getByLabelText('Contenido en Markdown') as HTMLTextAreaElement;
    textarea.focus();
    textarea.setSelectionRange(0, 4);

    await user.click(screen.getByRole('button', { name: 'Negrita' }));

    expect(onChange).toHaveBeenCalledWith('**hola** mundo');
  });

  it('expone la barra de herramientas con las acciones soportadas', () => {
    render(<Harness />);

    expect(
      screen.getByRole('toolbar', { name: 'Barra de herramientas Markdown' }),
    ).toBeInTheDocument();
    for (const label of ['Negrita', 'Cursiva', 'Enlace', 'Lista']) {
      expect(screen.getByRole('button', { name: label })).toBeInTheDocument();
    }
  });
});
