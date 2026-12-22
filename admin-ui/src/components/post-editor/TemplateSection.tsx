import { Select, theme } from 'antd';
import FormField from '../FormField';
import type { TemplateSummary } from '../../types/templates';

export interface TemplateSectionProps {
  /** Plantilla elegida; `null` = automática (defecto del tipo). */
  templateName: string | null;
  /** Plantillas de `GET /api/admin/templates`; se ofrecen solo las de detalle seleccionables. */
  templates: TemplateSummary[];
  loading?: boolean;
  loadError?: string | null;
  onTemplateNameChange: (value: string | null) => void;
}

/** Valor centinela del Select para «Automática»: AntD no admite `null` como valor. */
const AUTOMATIC_VALUE = '__automatic__';

export default function TemplateSection({
  templateName,
  templates,
  loading = false,
  loadError = null,
  onTemplateNameChange,
}: TemplateSectionProps) {
  const { token } = theme.useToken();

  // Solo se ofrecen las plantillas marcadas como seleccionables por la API.
  const selectableTemplates = templates.filter((template) => template.selectable === true);

  // Conservación+marcador: si la selección guardada no está en la lista
  // seleccionable (legada, borrada o aún no cargada) se muestra igualmente
  // para no perderla en silencio ni forzar «Automática», marcada como
  // «(guardada)».
  const preservedOption = (() => {
    if (!templateName) return [];
    if (selectableTemplates.some((template) => template.name === templateName)) {
      return [];
    }
    return [{ value: templateName, label: `${templateName} (guardada)` }];
  })();

  const options = [
    { value: AUTOMATIC_VALUE, label: 'Automática (por defecto)' },
    ...preservedOption,
    ...selectableTemplates.map((template) => ({
      value: template.name,
      label: template.modified ? `${template.name} (modificada)` : template.name,
    })),
  ];

  return (
    <section style={{ marginBottom: token.margin }}>
      <h3>Plantilla</h3>

      <FormField
        label="Plantilla"
        htmlFor="post-template"
        extra={
          loadError ? (
            <div style={{ color: token.colorWarning }}>{loadError}</div>
          ) : (
            <div style={{ color: token.colorTextSecondary }}>
              Con «Automática» se usa la plantilla por defecto del tipo.
            </div>
          )
        }
      >
        <Select
          id="post-template"
          aria-label="Plantilla"
          value={templateName ?? AUTOMATIC_VALUE}
          loading={loading}
          onChange={(value: string) =>
            onTemplateNameChange(value === AUTOMATIC_VALUE ? null : value)
          }
          options={options}
          style={{ width: '100%' }}
        />
      </FormField>
    </section>
  );
}
