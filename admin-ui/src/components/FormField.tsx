import type { ReactNode } from 'react';
import { Tooltip, theme } from 'antd';
import { QuestionCircleOutlined } from '@ant-design/icons';

export interface FormFieldProps {
  label: ReactNode;
  htmlFor?: string;
  /** Ayuda opcional; se muestra al pasar el cursor o enfocar el icono. */
  tooltip?: ReactNode;
  required?: boolean;
  /** Contenido bajo el control (p. ej. mensaje de error). */
  extra?: ReactNode;
  /** Contenido opcional alineado a la derecha de la etiqueta (misma fila). */
  headerRight?: ReactNode;
  children: ReactNode;
}

/**
 * Campo de formulario compartido: etiqueta en bloque separada del control
 * y separación vertical constante entre campos, ambas tomadas de los
 * tokens del tema (`theme.useToken()`), sin valores sueltos por página.
 * Preserva `htmlFor`/`id`, así el nombre accesible del control se deriva
 * del `<label>`. El icono de ayuda se renderiza fuera del `<label>` para
 * que no active el control asociado al pulsarlo.
 */
export default function FormField({
  label,
  htmlFor,
  tooltip,
  required = false,
  extra,
  headerRight,
  children,
}: FormFieldProps) {
  const { token } = theme.useToken();
  const helpLabel = typeof label === 'string' ? `Ayuda sobre ${label}` : 'Ayuda sobre este campo';

  const labelContent = (
    <>
      <span>{label}</span>
      {required ? (
        <span
          aria-hidden="true"
          style={{ marginInlineStart: token.marginXXS, color: token.colorError }}
        >
          *
        </span>
      ) : null}
    </>
  );

  return (
    <div style={{ marginBottom: token.margin }}>
      <div
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: token.marginXS,
          flexWrap: 'wrap',
          marginBottom: token.marginXS,
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', minWidth: 0 }}>
          {htmlFor ? (
            <label htmlFor={htmlFor} style={{ fontWeight: 500 }}>
              {labelContent}
            </label>
          ) : (
            <span style={{ fontWeight: 500 }}>{labelContent}</span>
          )}
          {tooltip ? (
            // trigger con 'focus' + tabIndex: el icono es alcanzable por
            // teclado y el tooltip aparece al recibir el foco (no solo hover).
            // El color sale del token del tema: contraste correcto en claro
            // y oscuro, sin rgba hardcodeado.
            <Tooltip title={tooltip} trigger={['hover', 'focus']}>
              <QuestionCircleOutlined
                role="img"
                tabIndex={0}
                aria-label={helpLabel}
                style={{
                  marginInlineStart: token.marginXS,
                  color: token.colorTextTertiary,
                  cursor: 'help',
                }}
              />
            </Tooltip>
          ) : null}
        </div>
        {headerRight ? (
          <div style={{ display: 'flex', alignItems: 'center', gap: token.marginXS, flexWrap: 'wrap', marginInlineStart: 'auto' }}>
            {headerRight}
          </div>
        ) : null}
      </div>
      {children}
      {extra ? <div style={{ marginTop: token.marginXS }}>{extra}</div> : null}
    </div>
  );
}
