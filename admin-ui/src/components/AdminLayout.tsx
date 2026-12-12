import {
  Layout,
  Menu,
  Button,
  Grid,
  Drawer,
  Alert,
} from 'antd';
import {
  MenuOutlined,
} from '@ant-design/icons';
import { useAuth } from '../context/AuthContext.tsx';
import {
  useNavigate, useLocation, Outlet
} from 'react-router-dom';
import { useState } from 'react';

const { Sider, Content, Header } = Layout;

export default function AdminLayout() {
  const { userEmail, logout, error, checkAuth } = useAuth();
  const navigate = useNavigate();
  const location = useLocation();
  const screens = Grid.useBreakpoint();
  const isDesktop = Boolean(screens.md);

  const menuItems = [
    { key: '/admin', label: 'Dashboard' },
    { key: '/admin/posts', label: 'Posts' },
    { key: '/admin/settings', label: 'Settings' },
  ];

  const handleMenuClick = (key: string) => {
    navigate(key);
  };

  const logoutHandler = () => {
    logout();
  };

  const [drawerOpen, setDrawerOpen] = useState(false);

  const toggleDrawer = () => setDrawerOpen((v) => !v);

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
            onClick={toggleDrawer}
            style={{ display: 'inline-flex' }}
          />
        )}
        <span>Skribo</span>
      </Header>

      <Layout>
        {isDesktop ? (
          <Sider
            trigger={null}
            width={240}
            style={{
              background: '#fff',
              borderInlineEnd: '1px solid #f0f0f0',
            }}
          >
            <div
              style={{
                display: 'flex',
                flexDirection: 'column',
                minHeight: '100%',
                padding: '1rem 0',
              }}
            >
              <div style={{ padding: '0 1rem 1rem' }}>
                <span
                  style={{
                    display: 'block',
                    wordBreak: 'break-word',
                    padding: '0 1rem',
                  }}
                >
                  {userEmail}
                </span>
              </div>
              <Menu
                mode="inline"
                selectedKeys={[location.pathname]}
                items={menuItems}
                style={{ flex: 1, borderInlineEnd: 0 }}
                onClick={({ key }) => { handleMenuClick(key); setDrawerOpen(false); }}
              />
              <div style={{ padding: '1rem' }}>
                <Button block onClick={logoutHandler}>
                  Cerrar sesión
                </Button>
              </div>
            </div>
          </Sider>
        ) : (
          <Drawer
            title="Skribo"
            placement="left"
            open={drawerOpen}
            onClose={() => setDrawerOpen(false)}
            styles={{ body: { padding: 0 } }}
          >
            <div
              style={{
                display: 'flex',
                flexDirection: 'column',
                minHeight: '100%',
                padding: '1rem 0',
              }}
            >
              <div style={{ padding: '0 1rem 1rem' }}>
                <span
                  style={{
                    display: 'block',
                    wordBreak: 'break-word',
                    padding: '0 1rem',
                  }}
                >
                  {userEmail}
                </span>
              </div>
              <Menu
                mode="inline"
                items={menuItems}
                style={{ flex: 1, borderInlineEnd: 0 }}
                onClick={({ key }) => { handleMenuClick(key); setDrawerOpen(false); }}
              />
              <div style={{ padding: '1rem' }}>
                <Button block onClick={logoutHandler}>
                  Cerrar sesión
                </Button>
              </div>
            </div>
          </Drawer>
        )}

        <Content style={{ padding: '1.5rem' }}>
          {error !== null && (
            <Alert
              type="error"
              showIcon
              message={error}
              action={
                <Button size="small" onClick={() => void checkAuth()}>
                  Reintentar
                </Button>
              }
              style={{ marginBottom: '1rem' }}
            />
          )}
          <Outlet />
        </Content>
      </Layout>
    </Layout>
  );
}