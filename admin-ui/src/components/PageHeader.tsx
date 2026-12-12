import type { ReactNode } from 'react';
import { Typography } from 'antd';

export interface PageHeaderProps {
  title: string;
  description?: string;
  extra?: ReactNode;
}

/** Encabezado común de página: título + descripción + acciones alineadas. */
export default function PageHeader({ title, description, extra }: PageHeaderProps) {
  return (
    <div
      style={{
        display: 'flex',
        alignItems: 'flex-start',
        justifyContent: 'space-between',
        flexWrap: 'wrap',
        gap: '0.75rem 1rem',
        marginBottom: '1.5rem',
      }}
    >
      <div style={{ minWidth: 0 }}>
        <h2 style={{ margin: '0 0 0.25rem' }}>{title}</h2>
        {description ? (
          <Typography.Text type="secondary" style={{ display: 'block', margin: 0 }}>
            {description}
          </Typography.Text>
        ) : null}
      </div>
      {extra ? (
        <div style={{ display: 'flex', alignItems: 'center', gap: '0.5rem' }}>{extra}</div>
      ) : null}
    </div>
  );
}
