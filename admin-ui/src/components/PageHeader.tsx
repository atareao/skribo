import type { CSSProperties, ReactNode } from 'react';
import { Typography, theme } from 'antd';

export interface PageHeaderProps {
  /**
   * Título semántico de la página. Se renderiza como h2 visualmente oculto
   * (sr-only) para mantener la jerarquía de encabezados sin duplicar la
   * navegación visual del shell.
   */
  title?: string;
  description?: string;
  extra?: ReactNode;
}

const SR_ONLY: CSSProperties = {
  position: 'absolute',
  width: 1,
  height: 1,
  padding: 0,
  margin: -1,
  overflow: 'hidden',
  clip: 'rect(0, 0, 0, 0)',
  whiteSpace: 'nowrap',
  border: 0,
};

/** Encabezado común de página: heading sr-only + descripción + acciones. */
export default function PageHeader({ title, description, extra }: PageHeaderProps) {
  const { token } = theme.useToken();
  if (!title && !description && !extra) {
    return null;
  }
  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'flex-start',
        justifyContent: 'space-between',
        flexWrap: 'wrap',
        rowGap: token.marginSM,
        columnGap: token.margin,
        marginBottom: token.marginLG,
      }}
    >
      <div style={{ minWidth: 0, flex: 1 }}>
        {title ? <h2 style={SR_ONLY}>{title}</h2> : null}
        {description ? (
          <Typography.Text type="secondary" style={{ display: 'block', margin: 0 }}>
            {description}
          </Typography.Text>
        ) : null}
      </div>
      {extra ? (
        <div style={{ display: 'flex', alignItems: 'center', gap: token.marginXS }}>{extra}</div>
      ) : null}
    </div>
  );
}
