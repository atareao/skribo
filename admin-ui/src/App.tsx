import { useState } from 'react';
import { Alert, Button, Drawer, Grid, Layout, Menu, Spin, Typography } from 'antd';
import { MenuOutlined } from '@ant-design/icons';
import { AuthProvider, useAuth } from './context/AuthContext.tsx';
import Login from './pages/Login.tsx';
import SetupWizard from './pages/SetupWizard.tsx';

const { Header, Sider, Content } = Layout;
const { Text, Title } = Typography;

function AdminLayout() {
  const { userEmail, logout, error, checkAuth } = useAuth();
  const [drawerOpen, setDrawerOpen] = useState<boolean>(false);
  const screens = Grid.useBreakpoint();
  // Mobile-First: <768px (md) -> Drawer; >=md -> Sider. Sin navegación duplicada.
  const isDesktop = Boolean(screens.md);

  const menuItems = [{ key: 'dashboard', label: 'Dashboard' }];

  const sidebarContent = (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        minHeight: '100%',
        padding: '1rem 0',
      }}
    >
      <div style={{ padding: '0 1rem 1rem' }}>
        <Text strong style={{ display: 'block', wordBreak: 'break-word' }}>
          {userEmail}
        </Text>
      </div>
      <Menu
        mode="inline"
        selectedKeys={['dashboard']}
        items={menuItems}
        style={{ flex: 1, borderInlineEnd: 0 }}
      />
      <div style={{ padding: '1rem' }}>
        <Button block onClick={logout}>
          Cerrar sesión
        </Button>
      </div>
    </div>
  );

  return (
    <Layout style={{ minHeight: '100vh' }}>
      <Header
        style={{
          display: 'flex',
          alignItems: 'center',
          gap: '0.75rem',
          padding: '0 1rem',
          background: '#fff',
          borderBottom: '1px solid #f0f0f0',
        }}
      >
        {!isDesktop && (
          <Button
            type="text"
            aria-label="Abrir menú"
            icon={<MenuOutlined />}
            onClick={() => setDrawerOpen(true)}
            style={{ display: 'inline-flex' }}
          />
        )}
        <Text strong>Skribo</Text>
      </Header>
      <Layout>
        {isDesktop ? (
          <Sider
            trigger={null}
            width={240}
            style={{ background: '#fff', borderInlineEnd: '1px solid #f0f0f0' }}
          >
            {sidebarContent}
          </Sider>
        ) : (
          <Drawer
            title="Skribo"
            placement="left"
            open={drawerOpen}
            onClose={() => setDrawerOpen(false)}
            styles={{ body: { padding: 0 } }}
          >
            {sidebarContent}
          </Drawer>
        )}
        <Content style={{ padding: '1.5rem' }}>
          {error !== null && (
            <Alert
              type="error"
              showIcon
              title={error}
              action={
                <Button size="small" onClick={() => void checkAuth()}>
                  Reintentar
                </Button>
              }
              style={{ marginBottom: '1rem' }}
            />
          )}
          <Title level={3}>Dashboard</Title>
          <Text type="secondary">Panel de administración.</Text>
        </Content>
      </Layout>
    </Layout>
  );
}

function AdminGate() {
  const { loading, userEmail, error, checkAuth } = useAuth();

  if (loading) {
    return (
      <div
        role="status"
        aria-label="Cargando sesión"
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

  // 401/403 => userEmail null sin error: mostrar Login.
  // Error de red/5xx/payload inválido => no forzar logout visual;
  // mostrar estado de error con reintento.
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
              title={error}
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

export default function App() {
  // El enrutado por window.location.pathname es TEMPORAL.
  // Al crecer la aplicación, migrar a react-router.
  if (window.location.pathname.startsWith('/admin/setup')) {
    return <SetupWizard />;
  }

  return (
    <AuthProvider>
      <AdminGate />
    </AuthProvider>
  );
}
