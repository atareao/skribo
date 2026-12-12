import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useRef, useState } from 'react';
import { describe, expect, it, vi } from 'vitest';
import { Input } from 'antd';
import type { TextAreaRef } from 'antd/es/input/TextArea';
import MarkdownToolbar from './MarkdownToolbar';

function Harness({ onInsertImage }: { onInsertImage?: () => void }) {
  const [value, setValue] = useState('Hola mundo');
  const ref = useRef<TextAreaRef | null>(null);
  return (
    <div>
      <MarkdownToolbar
        textareaRef={ref}
        value={value}
        onChange={setValue}
        onInsertImage={onInsertImage ?? (() => {})}
      />
      <Input.TextArea
        ref={ref}
        aria-label="Contenido"
        value={value}
        onChange={(e) => setValue(e.target.value)}
      />
      <output aria-label="valor">{value}</output>
    </div>
  );
}

describe('MarkdownToolbar', () => {
  it('inserta negrita envolviendo la selección', async () => {
    const user = userEvent.setup();
    render(<Harness />);

    const textarea = screen.getByLabelText('Contenido') as HTMLTextAreaElement;
    textarea.focus();
    textarea.setSelectionRange(5, 10);

    await user.click(screen.getByRole('button', { name: 'Negrita' }));

    expect(screen.getByLabelText('valor')).toHaveTextContent('Hola **mundo**');
  });

  it('dispara el callback de imagen', async () => {
    const user = userEvent.setup();
    const onInsertImage = vi.fn();
    render(<Harness onInsertImage={onInsertImage} />);

    await user.click(screen.getByRole('button', { name: 'Imagen' }));

    expect(onInsertImage).toHaveBeenCalledTimes(1);
  });
});
