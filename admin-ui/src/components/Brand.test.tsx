import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import Brand from './Brand.tsx';

describe('Brand', () => {
  it('muestra wordmark "Skribo" por defecto', () => {
    render(<Brand />);
    expect(screen.getByText('Skribo')).toBeInTheDocument();
    expect(screen.getByTestId('skribo-brand-mark')).toBeInTheDocument();
  });

  it('con collapsed oculta wordmark y conserva la marca', () => {
    render(<Brand collapsed />);
    expect(screen.queryByText('Skribo')).not.toBeInTheDocument();
    expect(screen.getByTestId('skribo-brand-mark')).toBeInTheDocument();
    // El icono de marca permanece (FileTextOutlined dentro del mark).
    expect(screen.getByTestId('skribo-brand-mark').querySelector('span')).not.toBeNull();
  });
});
