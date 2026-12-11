import { Button, Card, Typography } from 'antd';

const { Title, Paragraph } = Typography;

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
      <Card style={{ width: '100%', maxWidth: 420, textAlign: 'center' }}>
        <Title level={2}>Skribo</Title>
        <Paragraph>Accede al panel de administración.</Paragraph>
        <Button type="primary" size="large" block onClick={handleLogin}>
          Iniciar sesión con Pocket ID
        </Button>
      </Card>
    </main>
  );
}
