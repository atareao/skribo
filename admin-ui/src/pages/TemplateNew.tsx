import { Alert, Button, Input, Modal, Space, message, theme } from 'antd';
import { useCallback, useEffect, useRef, useState } from 'react';
import { Link, useBlocker, useNavigate } from 'react-router-dom';
import PageHeader from '../components/PageHeader.tsx';
import FormField from '../components/FormField.tsx';
import { createTemplate } from '../api/templates';
import { useUnsavedChangesWarning } from '../hooks/useDraftAutosave.ts';
import {
  errorMessage,
  isValidTemplateName,
  STARTER_SOURCE,
  TEMPLATE_NAME_ERROR,
} from './template-helpers.ts';

export default function TemplateNew() {
  const { token } = theme.useToken();
  const navigate = useNavigate();
  const [name, setName] = useState('');
  const [source, setSource] = useState(STARTER_SOURCE);
  const [nameError, setNameError] = useState<string | null>(null);
  const [createError, setCreateError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);

  const isDirty = name.trim() !== '' || source !== STARTER_SOURCE;
  const isDirtyRef = useRef(false);
  useEffect(() => {
    isDirtyRef.current = isDirty;
  }, [isDirty]);
  const blocker = useBlocker(() => isDirtyRef.current);
  useUnsavedChangesWarning(isDirty);

  const handleSave = useCallback(async () => {
    const trimmedName = name.trim();
    if (!isValidTemplateName(trimmedName)) {
      setNameError(TEMPLATE_NAME_ERROR);
      return;
    }
    setCreating(true);
    setNameError(null);
    setCreateError(null);
    try {
      await createTemplate({ name: trimmedName, source });
      // Al crear con éxito desactivamos el guard antes de navegar.
      isDirtyRef.current = false;
      void message.success('Plantilla creada');
      navigate(`/admin/templates/${encodeURIComponent(trimmedName)}`);
    } catch (err) {
      setCreateError(errorMessage(err, 'Error al crear la plantilla'));
    } finally {
      setCreating(false);
    }
  }, [name, navigate, source]);

  return (
    <div>
      <PageHeader
        title="Nueva plantilla"
        description="Crea una plantilla ad-hoc. Tras guardarla podrás previsualizarla y editarla."
        extra={<Link to="/admin/templates">Volver a la lista de plantillas</Link>}
      />

      {createError ? (
        <Alert
          type="error"
          title={createError}
          showIcon
          role="alert"
          style={{ marginBottom: token.margin }}
        />
      ) : null}

      <FormField
        label="Nombre"
        htmlFor="new-template-name"
        extra={
          <span style={{ color: token.colorTextSecondary }}>
            Minúsculas, dígitos, guiones o guiones bajos; termina en .html (p. ej. landing.html).
          </span>
        }
      >
        <Input
          id="new-template-name"
          aria-label="Nombre"
          placeholder="landing.html"
          value={name}
          status={nameError ? 'error' : undefined}
          onChange={(e) => {
            setName(e.target.value);
            if (nameError) setNameError(null);
          }}
        />
      </FormField>
      {nameError ? (
        <div id="new-template-name-error">
          <Alert
            type="error"
            title={nameError}
            showIcon
            role="alert"
            style={{ marginBottom: token.margin }}
          />
        </div>
      ) : null}

      <FormField label="Código fuente inicial" htmlFor="new-template-source">
        <Input.TextArea
          id="new-template-source"
          aria-label="Código fuente inicial"
          value={source}
          rows={14}
          style={{ fontFamily: token.fontFamilyCode }}
          onChange={(e) => setSource(e.target.value)}
        />
      </FormField>

      <Space wrap style={{ marginTop: token.margin }}>
        <Button type="primary" loading={creating} disabled={creating} onClick={() => void handleSave()}>
          Guardar
        </Button>
        <Button onClick={() => navigate('/admin/templates')}>Cancelar</Button>
      </Space>

      <Modal
        title="Cambios sin guardar"
        open={blocker.state === 'blocked'}
        okText="Salir sin guardar"
        cancelText="Quedarme"
        onOk={() => blocker.proceed?.()}
        onCancel={() => blocker.reset?.()}
      >
        <p>Tienes cambios sin guardar. Si sales ahora, se perderán.</p>
      </Modal>
    </div>
  );
}
