import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import PageHeader from './PageHeader.tsx';

describe('PageHeader', () => {
  it('renderiza título, descripción y acciones alineadas', async () => {
    const user = userEvent.setup();
    const onAction = vi.fn();
    render(
      <PageHeader
        title="Posts"
        description="Gestiona las entradas"
        extra={
          <button type="button" onClick={onAction}>
            Nuevo
          </button>
        }
      />,
    );
    expect(screen.getByRole('heading', { name: 'Posts' })).toBeInTheDocument();
    expect(screen.getByText('Gestiona las entradas')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: /nuevo/i }));
    expect(onAction).toHaveBeenCalledTimes(1);
  });
});
