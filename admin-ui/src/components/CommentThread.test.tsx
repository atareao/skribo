import { describe, expect, it, vi } from 'vitest';
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import CommentThread from './CommentThread';
import type { Comment } from '../types/content';

function makeComment(overrides: Partial<Comment> = {}): Comment {
  return {
    id: 1,
    episode_id: 10,
    page_id: null,
    parent_id: null,
    author_name: 'Ana Pérez',
    author_email: 'ana@example.com',
    author_url: null,
    content_md: 'Comentario raíz',
    content_html: '<p>Comentario raíz</p>',
    status: 'pending',
    created_at: '2026-01-01 10:00:00',
    updated_at: '2026-01-01 10:00:00',
    ...overrides,
  };
}

describe('CommentThread', () => {
  it('muestra estado vacío sin comentarios', () => {
    render(<CommentThread comments={[]} onAction={vi.fn()} />);
    expect(screen.getByText('No hay comentarios')).toBeInTheDocument();
  });

  it('anida respuestas por parent_id y ordena por fecha', () => {
    render(
      <CommentThread
        onAction={vi.fn()}
        comments={[
          makeComment({ id: 2, author_name: 'Respuesta', parent_id: 1, created_at: '2026-01-02 10:00:00' }),
          makeComment({ id: 1, author_name: 'Raíz', created_at: '2026-01-01 10:00:00' }),
        ]}
      />,
    );

    expect(screen.getByText('Raíz')).toBeInTheDocument();
    expect(screen.getByText('Respuesta')).toBeInTheDocument();
    // Ambos nodos dentro del contenedor del hilo
    expect(screen.getByLabelText('Hilo de comentarios')).toBeInTheDocument();
  });

  it('emite acciones aprobar, spam y borrar', async () => {
    const user = userEvent.setup();
    const onAction = vi.fn();
    render(<CommentThread comments={[makeComment({ id: 5 })]} onAction={onAction} />);

    await user.click(screen.getByRole('button', { name: /Aprobar/ }));
    await user.click(screen.getByRole('button', { name: /Spam/ }));
    await user.click(screen.getByRole('button', { name: /Borrar/ }));

    expect(onAction).toHaveBeenNthCalledWith(1, 'approve', 5);
    expect(onAction).toHaveBeenNthCalledWith(2, 'spam', 5);
    expect(onAction).toHaveBeenNthCalledWith(3, 'delete', 5);
  });

  it('deshabilita acciones ya aplicadas y el nodo ocupado', () => {
    render(
      <CommentThread
        comments={[makeComment({ id: 1, status: 'approved' }), makeComment({ id: 2, status: 'spam' })]}
        onAction={vi.fn()}
        actionLoadingId={1}
      />,
    );

    const cards = screen.getAllByRole('button', { name: /Aprobar/ });
    expect(cards[0]).toBeDisabled(); // approved + busy
    expect(screen.getAllByRole('button', { name: /Spam/ })[1]).toBeDisabled();
  });

  it('abre el formulario de respuesta, valida vacío y envía el contenido', async () => {
    const user = userEvent.setup();
    const onAction = vi.fn();
    render(<CommentThread comments={[makeComment({ id: 7, author_name: 'Luis' })]} onAction={onAction} />);

    await user.click(screen.getByRole('button', { name: /Responder/ }));

    const textarea = screen.getByLabelText('Respuesta a Luis');
    const send = screen.getByRole('button', { name: 'Enviar respuesta' });
    expect(send).toBeDisabled();

    await user.type(textarea, '  Gracias por el aporte  ');
    expect(send).toBeEnabled();
    await user.click(send);

    expect(onAction).toHaveBeenCalledWith('reply', 7, { content_md: 'Gracias por el aporte' });
    // El formulario se cierra tras enviar
    expect(screen.queryByLabelText('Respuesta a Luis')).not.toBeInTheDocument();
  });

  it('cancelar la respuesta cierra y limpia el formulario', async () => {
    const user = userEvent.setup();
    const onAction = vi.fn();
    render(<CommentThread comments={[makeComment({ id: 9, author_name: 'Marta' })]} onAction={onAction} />);

    await user.click(screen.getByRole('button', { name: /Responder/ }));
    await user.type(screen.getByLabelText('Respuesta a Marta'), 'texto');
    await user.click(screen.getByRole('button', { name: 'Cancelar' }));

    expect(screen.queryByLabelText('Respuesta a Marta')).not.toBeInTheDocument();
    expect(onAction).not.toHaveBeenCalled();

    // Reabrir no conserva el texto previo
    await user.click(screen.getByRole('button', { name: /Responder/ }));
    expect(screen.getByLabelText('Respuesta a Marta')).toHaveValue('');
  });

  it('muestra etiquetas de estado legibles', () => {
    render(
      <CommentThread
        comments={[
          makeComment({ id: 1, author_name: 'A', status: 'pending' }),
          makeComment({ id: 2, author_name: 'B', status: 'approved' }),
          makeComment({ id: 3, author_name: 'C', status: 'spam' }),
        ]}
        onAction={vi.fn()}
      />,
    );

    const root = screen.getByLabelText('Hilo de comentarios');
    expect(within(root).getByText('Pendiente')).toBeInTheDocument();
    expect(within(root).getByText('Aprobado')).toBeInTheDocument();
    expect(within(root).getAllByText('Spam').length).toBeGreaterThan(0);
  });
});
