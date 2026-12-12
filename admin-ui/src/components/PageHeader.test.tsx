import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { ConfigProvider } from 'antd';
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

  it('deriva los espaciados de los tokens del tema', () => {
    const { container } = render(
      <ConfigProvider
        theme={{ token: { marginLG: 23, marginSM: 11, margin: 17, marginXXS: 3, marginXS: 5 } }}
      >
        <PageHeader
          title="Posts"
          description="Gestiona las entradas"
          extra={<button type="button">Nuevo</button>}
        />
      </ConfigProvider>,
    );

    const root = container.firstElementChild as HTMLElement;
    expect(root.style.marginBottom).toBe('23px');

    expect(root.style.rowGap).toBe('11px');
    expect(root.style.columnGap).toBe('17px');

    const heading = screen.getByRole('heading', { name: 'Posts' });
    expect(heading.style.marginBottom).toBe('3px');
    expect(heading.style.marginTop).toBe('0px');
    expect(heading.style.marginLeft).toBe('0px');
    expect(heading.style.marginRight).toBe('0px');

    const actions = screen.getByRole('button', { name: /nuevo/i }).parentElement as HTMLElement;
    expect(actions.style.gap).toBe('5px');
  });

  it('usa los valores por defecto de antd sin ConfigProvider', () => {
    const { container } = render(
      <PageHeader
        title="Posts"
        description="Gestiona las entradas"
        extra={<button type="button">Nuevo</button>}
      />,
    );

    const root = container.firstElementChild as HTMLElement;
    expect(root.style.marginBottom).toBe('24px');
    expect(root.style.rowGap).toBe('12px');
    expect(root.style.columnGap).toBe('16px');

    const heading = screen.getByRole('heading', { name: 'Posts' });
    expect(heading.style.marginBottom).toBe('4px');
    expect(heading.style.marginTop).toBe('0px');
    expect(heading.style.marginLeft).toBe('0px');
    expect(heading.style.marginRight).toBe('0px');

    const actions = screen.getByRole('button', { name: /nuevo/i }).parentElement as HTMLElement;
    expect(actions.style.gap).toBe('8px');
  });
});
