import { FileTextOutlined } from '@ant-design/icons';
import { BRAND_COLOR } from '../theme/tokens.ts';

export interface BrandProps {
  /** Tamaño del wordmark (font-size). */
  size?: number;
  /** Si es true, muestra solo la marca (sidebar colapsado), sin el wordmark. */
  collapsed?: boolean;
}

/**
 * Identidad de marca del panel: icono sobre fondo teal + wordmark «Skribo».
 * El color es constante de marca (no depende del algoritmo claro/oscuro).
 */
export default function Brand({ size = 20, collapsed = false }: BrandProps) {
  return (
    <span
      data-testid="skribo-brand"
      style={{
        display: 'inline-flex',
        alignItems: 'center',
        gap: '0.5rem',
        fontSize: size,
        fontWeight: 700,
        lineHeight: 1,
        letterSpacing: '-0.01em',
      }}
    >
      <span
        data-testid="skribo-brand-mark"
        aria-hidden="true"
        style={{
          display: 'inline-flex',
          alignItems: 'center',
          justifyContent: 'center',
          width: size + 12,
          height: size + 12,
          borderRadius: 8,
          backgroundColor: BRAND_COLOR,
          color: '#ffffff',
          fontSize: size,
        }}
      >
        <FileTextOutlined aria-hidden="true" />
      </span>
      {collapsed ? null : <span>Skribo</span>}
    </span>
  );
}
