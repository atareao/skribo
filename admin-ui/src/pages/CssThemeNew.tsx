import { Alert, Button, Input, Modal, Space, Tabs, message, theme } from 'antd';
import { useCallback, useEffect, useRef, useState } from 'react';
import { Link, useBlocker, useNavigate } from 'react-router-dom';
import PageHeader from '../components/PageHeader.tsx';
import FormField from '../components/FormField.tsx';
import { createCssTheme } from '../api/cssThemes';
import { useUnsavedChangesWarning } from '../hooks/useDraftAutosave.ts';
import { errorMessage } from './template-helpers.ts';
import {
  CSS_THEME_NAME_ERROR,
  STARTER_CSS,
  buildPreviewDoc,
  isValidCssThemeName,
} from './css-theme-helpers.ts';

export default function CssThemeNew() {
  const { token } = theme.useToken();
  const navigate = useNavigate();
  const [name, setName] = useState('');
  const [note, setNote] = useState('');
  const [cssContent, setCssContent] = useState(STARTER_CSS);
  const [nameError, setNameError] = useState<string | null>(null);
  const [createError, setCreateError] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [previewHtml, setPreviewHtml] = useState<string | null>(null);
  const [previewing, setPreviewing] = useState(false);
  const [previewError, setPreviewError] = useState<string | null>(null);

  const isDirty = name.trim() !== '' || note.trim() !== '' || cssContent !== STARTER_CSS;
  const isDirtyRef = useRef(false);
  useEffect(() => {
    isDirtyRef.current = isDirty;
  }, [isDirty]);
  const blocker = useBlocker(() => isDirtyRef.current);
  useUnsavedChangesWarning(isDirty);

  const handleSave = useCallback(async () => {
    const trimmedName = name.trim();
    if (!isValidCssThemeName(trimmedName)) {
      setNameError(CSS_THEME_NAME_ERROR);
      return;
    }
    if (!cssContent.trim()) {
      setCreateError('El CSS es obligatorio');
      return;
    }
    setCreating(true);
    setNameError(null);
    setCreateError(null);
    try {
      await createCssTheme({
        name: trimmedName,
        css_content: cssContent,
        ...(note.trim() ? { note: note.trim() } : {}),
      });
      isDirtyRef.current = false;
      void message.success('Tema CSS creado');
      navigate(`/admin/css-themes/${encodeURIComponent(trimmedName)}`);
    } catch (err) {
      setCreateError(errorMessage(err, 'Error al crear el tema CSS'));
    } finally {
      setCreating(false);
    }
  }, [name, note, cssContent, navigate]);

  const handlePreview = useCallback(async () => {
    const trimmedName = name.trim();
    if (!isValidCssThemeName(trimmedName)) {
      setNameError(CSS_THEME_NAME_ERROR);
      return;
    }
    setPreviewing(true);
    setPreviewError(null);
    try {
      const previewDoc = buildPreviewDoc(cssContent);
      setPreviewHtml(previewDoc);
    } catch (err) {
      setPreviewError(errorMessage(err, 'Error al generar la vista previa'));
    } finally {
      setPreviewing(false);
    }
  }, [name, cssContent]);

  return (
    <div>
      <PageHeader
        title="Nuevo tema CSS"
        description="Crea un tema CSS ad-hoc. Tras guardarlo podrás previsualizarlo y editarlo."
        extra={<Link to="/admin/css-themes">Volver a la lista de temas CSS</Link>}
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

      <Tabs
        items={[
          {
            key: 'source',
            label: 'Código fuente',
            children: (
              <>
                <FormField
                  label="Nombre"
                  htmlFor="new-css-theme-name"
                  extra={
                    <span style={{ color: token.colorTextSecondary }}>
                      Minúsculas, dígitos y guiones (p. ej. mi-tema). No se permite "active" (reservado).
                    </span>
                  }
                >
                  <Input
                    id="new-css-theme-name"
                    aria-label="Nombre"
                    placeholder="mi-tema"
                    value={name}
                    aria-invalid={nameError ? true : undefined}
                    aria-describedby={nameError ? 'new-css-theme-name-error' : undefined}
                    status={nameError ? 'error' : undefined}
                    onChange={(e) => {
                      setName(e.target.value);
                      if (nameError) setNameError(null);
                    }}
                  />
                </FormField>
                {nameError ? (
                  <div id="new-css-theme-name-error">
                    <Alert
                      type="error"
                      title={nameError}
                      showIcon
                      role="alert"
                      style={{ marginBottom: token.margin }}
                    />
                  </div>
                ) : null}

                <FormField label="Nota (opcional)" htmlFor="new-css-theme-note">
                  <Input
                    id="new-css-theme-note"
                    aria-label="Nota (opcional)"
                    placeholder="Descripción breve del cambio (opcional)"
                    value={note}
                    onChange={(e) => setNote(e.target.value)}
                  />
                </FormField>

                <FormField label="CSS" htmlFor="new-css-theme-content">
                  <Input.TextArea
                    id="new-css-theme-content"
                    aria-label="CSS"
                    value={cssContent}
                    rows={14}
                    style={{ fontFamily: token.fontFamilyCode }}
                    onChange={(e) => setCssContent(e.target.value)}
                  />
                </FormField>
              </>
            ),
          },
          {
            key: 'preview',
            label: 'Vista previa',
            children: (
              <div style={{ minHeight: 300 }}>
                {previewHtml ? (
                  <iframe
                    srcDoc={previewHtml}
                    sandbox=""
                    style={{
                      width: '100%',
                      height: '500px',
                      border: `1px solid ${token.colorBorder}`,
                      borderRadius: token.borderRadius,
                      background: token.colorBgContainer,
                    }}
                    title="Vista previa del tema CSS"
                  />
                ) : previewError ? (
                  <Alert
                    type="error"
                    title="Error al generar la vista previa"
                    message={previewError}
                    showIcon
                    style={{ marginTop: token.marginLG }}
                  />
                ) : (
                  <div
                    style={{
                      display: 'flex',
                      flexDirection: 'column',
                      alignItems: 'center',
                      justifyContent: 'center',
                      minHeight: '300px',
                      textAlign: 'center',
                      color: token.colorTextSecondary,
                      padding: token.paddingLG,
                    }}
                  >
                    <p style={{ marginBottom: token.marginLG }}>
                      No hay vista previa disponible. Introduce el nombre y el CSS,
                      luego pulsa el botón para generarla.
                    </p>
                    <Button
                      type="primary"
                      loading={previewing}
                      disabled={previewing || name.trim() === ''}
                      onClick={() => void handlePreview()}
                    >
                      Generar vista previa
                    </Button>
                  </div>
                )}
              </div>
            ),
          },
        ]}
        defaultActiveKey="source"
        style={{ marginBottom: token.marginLG }}
      />

      <Space wrap style={{ marginTop: token.margin }}>
        <Button type="primary" loading={creating} disabled={creating} onClick={() => void handleSave()}>
          Guardar
        </Button>
        <Button onClick={() => navigate('/admin/css-themes')}>Cancelar</Button>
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