import { useState } from 'react';
import { Alert, Button, Card, Form, Input, Typography, message } from 'antd';
import type { FormProps } from 'antd';
import Brand from '../components/Brand.tsx';
import { BRAND_COLOR } from '../theme/tokens.ts';

const { Title, Paragraph } = Typography;

export interface SetupFormValues {
  site_url: string;
  site_title: string;
  author_name: string;
  oidc_issuer: string;
  oidc_client_id: string;
  oidc_client_secret: string;
  admin_email: string;
}

interface SetupErrorResponse {
  error?: string;
}

const FALLBACK_REDIRECT = '/auth/oidc/login';

export default function SetupWizard() {
  const [form] = Form.useForm<SetupFormValues>();
  const [loading, setLoading] = useState<boolean>(false);
  const [serverError, setServerError] = useState<string | null>(null);

  const handleFinish: FormProps<SetupFormValues>['onFinish'] = async (
    values,
  ) => {
    setServerError(null);
    setLoading(true);
    let errorMessage: string | null = null;
    try {
      const response = await fetch('/admin/setup', {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Accept: 'application/json',
        },
        body: JSON.stringify(values),
        redirect: 'manual',
      });

      // Backend devuelve 302 con Location: /auth/oidc/login en éxito.
      // Con redirect: 'manual', response.type === 'opaqueredirect' (status === 0).
      const isRedirect = response.type === 'opaqueredirect' || response.status === 0;

      if (isRedirect) {
        window.location.href = FALLBACK_REDIRECT;
        return;
      }

      // Errores: 400/409/500 con cuerpo JSON { error: "..." }
      const data: SetupErrorResponse =
        (await response.json().catch(() => ({}))) as SetupErrorResponse;

      errorMessage =
        data.error ?? `Error del servidor (${response.status})`;
    } catch {
      errorMessage =
        'No se pudo contactar con el servidor. Inténtalo de nuevo.';
    } finally {
      setLoading(false);
    }
    if (errorMessage !== null) {
      setServerError(errorMessage);
      void message.error(errorMessage);
    }
  };

  return (
    <main
      style={{
        minHeight: '100vh',
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        padding: '1rem',
        boxSizing: 'border-box',
      }}
    >
      <Card
        style={{
          width: '100%',
          maxWidth: 560,
          borderTop: `4px solid ${BRAND_COLOR}`,
        }}
      >
        <div style={{ marginBottom: '0.5rem' }}>
          <Brand size={22} />
        </div>
        <Title level={2}>Configuración inicial</Title>
        <Paragraph>
          Completa los datos del sitio y del proveedor de identidad (OIDC)
          para crear la cuenta de administración.
        </Paragraph>

        {serverError ? (
          <Alert
            type="error"
            showIcon
            title={serverError}
            style={{ marginBottom: 16 }}
            closable
            onClose={() => setServerError(null)}
          />
        ) : null}

        <Form<SetupFormValues>
          form={form}
          layout="vertical"
          onFinish={handleFinish}
          disabled={loading}
        >
          <Form.Item
            label="URL del sitio"
            name="site_url"
            rules={[
              { required: true, message: 'La URL del sitio es obligatoria' },
              { type: 'url', message: 'Introduce una URL válida' },
            ]}
          >
            <Input placeholder="https://ejemplo.com" autoComplete="url" />
          </Form.Item>

          <Form.Item
            label="Título del sitio"
            name="site_title"
            rules={[
              { required: true, message: 'El título del sitio es obligatorio' },
            ]}
          >
            <Input placeholder="Mi sitio" autoComplete="organization" />
          </Form.Item>

          <Form.Item
            label="Nombre del autor"
            name="author_name"
            rules={[
              { required: true, message: 'El nombre del autor es obligatorio' },
            ]}
          >
            <Input placeholder="Nombre y apellidos" autoComplete="name" />
          </Form.Item>

          <Form.Item
            label="Issuer OIDC"
            name="oidc_issuer"
            rules={[
              { required: true, message: 'El issuer OIDC es obligatorio' },
              { type: 'url', message: 'Introduce una URL válida' },
            ]}
          >
            <Input placeholder="https://idp.ejemplo.com" autoComplete="url" />
          </Form.Item>

          <Form.Item
            label="Client ID OIDC"
            name="oidc_client_id"
            rules={[
              { required: true, message: 'El client ID es obligatorio' },
            ]}
          >
            <Input placeholder="Client ID" autoComplete="off" />
          </Form.Item>

          <Form.Item
            label="Client Secret OIDC"
            name="oidc_client_secret"
            rules={[
              { required: true, message: 'El client secret es obligatorio' },
            ]}
          >
            <Input.Password placeholder="Client secret" autoComplete="new-password" />
          </Form.Item>

          <Form.Item
            label="Email del administrador"
            name="admin_email"
            rules={[
              { required: true, message: 'El email es obligatorio' },
              { type: 'email', message: 'Introduce un email válido' },
            ]}
          >
            <Input
              placeholder="admin@ejemplo.com"
              autoComplete="email"
              inputMode="email"
            />
          </Form.Item>

          <Form.Item>
            <Button
              type="primary"
              htmlType="submit"
              loading={loading}
              disabled={loading}
              block
            >
              Guardar configuración
            </Button>
          </Form.Item>
        </Form>
      </Card>
    </main>
  );
}