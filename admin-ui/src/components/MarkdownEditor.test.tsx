import { describe, expect, it, vi } from 'vitest';
import { useState } from 'react';
import { render, screen } from '@testing-library/react';
import { ConfigProvider, theme } from 'antd';
import type { GlobalToken } from 'antd';
import { setupUser } from '../test-utils/user';
import { darkTheme } from '../theme/tokens';
import MarkdownEditor from './MarkdownEditor';

function Harness({
  initial = '',
  onChange,
  siteUrl,
}: {
  initial?: string;
  onChange?: (value: string) => void;
  siteUrl?: string;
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
      siteUrl={siteUrl}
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

  it('en modo oscuro el contenedor de vista previa usa el fondo del tema, no un hardcoded claro', async () => {
    const user = setupUser();
    let darkToken: GlobalToken | null = null;
    function TokenProbe() {
      darkToken = theme.useToken().token;
      return null;
    }
    render(
      <ConfigProvider theme={darkTheme}>
        <TokenProbe />
        <Harness initial="# Hola" />
      </ConfigProvider>,
    );

    await user.click(screen.getByRole('tab', { name: 'Vista previa' }));
    const heading = await screen.findByRole('heading', { name: 'Hola' });
    // h1 → div de bloques → contenedor con estilo del preview.
    const container = heading.parentElement?.parentElement as HTMLElement;
    expect(container).toBeTruthy();

    // Normalizamos igual que hace el DOM para comparar sin depender del formato.
    const darkRef = document.createElement('div');
    darkRef.style.background = darkToken!.colorBgContainer;
    const lightRef = document.createElement('div');
    lightRef.style.background = '#fafafa';

    expect(container.style.background).toBe(darkRef.style.background);
    expect(container.style.background).not.toBe(lightRef.style.background);
  });

  it('la vista previa renderiza imágenes con src y alt', async () => {
    const user = setupUser();
    render(<Harness initial="![Portada](https://example.com/img.jpg)" />);

    await user.click(screen.getByRole('tab', { name: 'Vista previa' }));
    const img = await screen.findByRole('img', { name: 'Portada' });
    expect(img).toHaveAttribute('src', 'https://example.com/img.jpg');
  });

  it('la vista previa renderiza enlaces seguros abriéndolos en pestaña nueva', async () => {
    const user = setupUser();
    render(<Harness initial="[atareao](https://atareao.es)" />);

    await user.click(screen.getByRole('tab', { name: 'Vista previa' }));
    const link = await screen.findByRole('link', { name: 'atareao' });
    expect(link).toHaveAttribute('href', 'https://atareao.es');
    expect(link).toHaveAttribute('target', '_blank');
    expect(link).toHaveAttribute('rel', 'noopener noreferrer');
  });

  it('la vista previa no renderiza enlaces con esquema javascript:', async () => {
    const user = setupUser();
    render(<Harness initial="[click](javascript:alert(1))" />);

    await user.click(screen.getByRole('tab', { name: 'Vista previa' }));
    expect(screen.queryByRole('link')).not.toBeInTheDocument();
    expect(await screen.findByText('click')).toBeInTheDocument();
  });

  it('la vista previa soporta imagen dentro de enlace (patrón migrado de WordPress)', async () => {
    const user = setupUser();
    render(
      <Harness
        initial='[![Portada](https://example.com/img.jpg "Título")](https://example.com/post)'
      />,
    );

    await user.click(screen.getByRole('tab', { name: 'Vista previa' }));
    const link = await screen.findByRole('link');
    expect(link).toHaveAttribute('href', 'https://example.com/post');
    const img = screen.getByRole('img', { name: 'Portada' });
    expect(link).toContainElement(img);
    expect(img).toHaveAttribute('src', 'https://example.com/img.jpg');
  });

  it('reescribe a relativas las URLs absolutas propias del sitio en la vista previa', async () => {
    const user = setupUser();
    render(
      <Harness
        siteUrl="https://atareao.es/"
        initial="![Portada](https://atareao.es/wp-content/uploads/2018/01/foto.jpg)"
      />,
    );

    await user.click(screen.getByRole('tab', { name: 'Vista previa' }));
    const img = await screen.findByRole('img', { name: 'Portada' });
    expect(img).toHaveAttribute('src', '/wp-content/uploads/2018/01/foto.jpg');
  });

  it('sin siteUrl la vista previa conserva las URLs absolutas', async () => {
    const user = setupUser();
    render(
      <Harness initial="![Portada](https://atareao.es/wp-content/uploads/2018/01/foto.jpg)" />,
    );

    await user.click(screen.getByRole('tab', { name: 'Vista previa' }));
    const img = await screen.findByRole('img', { name: 'Portada' });
    expect(img).toHaveAttribute('src', 'https://atareao.es/wp-content/uploads/2018/01/foto.jpg');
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
