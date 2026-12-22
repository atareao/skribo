import { Button, Card, Typography } from 'antd';
import Brand from '../components/Brand.tsx';
import { BRAND_COLOR } from '../theme/tokens.ts';

const { Paragraph } = Typography;

export default function Login() {
  const handleLogin = (): void => {
    window.location.href = '/auth/oidc/login';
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
          maxWidth: 420,
          textAlign: 'center',
          borderTop: `4px solid ${BRAND_COLOR}`,
        }}
      >
        <h1 style={{ margin: '0 0 0.75rem' }}>
          <Brand size={26} />
        </h1>
        <Paragraph>Accede al panel de administración.</Paragraph>
        <Button type="primary" size="large" block onClick={handleLogin}>
          Iniciar sesión con Pocket ID
        </Button>
      </Card>
    </main>
  );
}
