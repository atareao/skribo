import { Spin, Alert, Button } from 'antd';
import { useAuth } from '../context/AuthContext.tsx';
import AdminLayout from './AdminLayout.tsx';
import Login from '../pages/Login.tsx';

export default function AdminGate() {
  const { loading, userEmail, error, checkAuth } = useAuth();

  if (loading) {
    return (
      <div
        role="status"
        aria-label="Cargando sesión"
        aria-live="polite"
        style={{
          minHeight: '100vh',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <Spin size="large" />
      </div>
    );
  }

  if (userEmail === null) {
    if (error !== null) {
      return (
        <div
          style={{
            minHeight: '100vh',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            padding: '1rem',
            boxSizing: 'border-box',
          }}
        >
          <div style={{ width: '100%', maxWidth: 420 }}>
            <Alert
              type="error"
              showIcon
              message={error}
              action={
                <Button size="small" onClick={() => void checkAuth()}>
                  Reintentar
                </Button>
              }
            />
          </div>
        </div>
      );
    }
    return <Login />;
  }

  return <AdminLayout />;
}