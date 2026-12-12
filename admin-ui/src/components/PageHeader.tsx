import type { ReactNode } from 'react';
import { Typography, theme } from 'antd';

export interface PageHeaderProps {
  title: string;
  description?: string;
  extra?: ReactNode;
}

/** Encabezado común de página: título + descripción + acciones alineadas. */
export default function PageHeader({ title, description, extra }: PageHeaderProps) {
  const { token } = theme.useToken();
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
      <div style={{ minWidth: 0 }}>
        <h2 style={{ margin: 0, marginBottom: token.marginXXS }}>{title}</h2>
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
