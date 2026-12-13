import { useState } from 'react';
import {
  Alert,
  Breadcrumb,
  Button,
  Drawer,
  Dropdown,
  Grid,
  Layout,
  Menu,
  Typography,
  theme,
} from 'antd';
import type { MenuProps } from 'antd';
import {
  DashboardOutlined,
  FileTextOutlined,
  LogoutOutlined,
  MenuOutlined,
  MoonOutlined,
  PictureOutlined,
  SettingOutlined,
  SunOutlined,
  SwapOutlined,
  UserOutlined,
} from '@ant-design/icons';
import { Outlet, useLocation, useNavigate } from 'react-router-dom';
import { useAuth } from '../context/AuthContext.tsx';
import { useTheme } from '../theme/ThemeContext.tsx';
import Brand from './Brand.tsx';

const { Sider, Content, Header, Footer } = Layout;
const { Text } = Typography;

interface NavItem {
  key: string;
  label: string;
  icon: React.ReactNode;
}

const NAV_ITEMS: NavItem[] = [
  { key: '/admin', label: 'Dashboard', icon: <DashboardOutlined /> },
  { key: '/admin/posts', label: 'Posts', icon: <FileTextOutlined /> },
  { key: '/admin/media', label: 'Medios', icon: <PictureOutlined /> },
  { key: '/admin/redirects', label: 'Redirecciones', icon: <SwapOutlined /> },
  { key: '/admin/settings', label: 'Settings', icon: <SettingOutlined /> },
];

function breadcrumbLabel(pathname: string): string {
  const match = NAV_ITEMS.find((item) => item.key === pathname);
  if (match) {
    return match.label;
  }
  if (pathname.startsWith('/admin/posts/new')) {
    return 'Nuevo post';
  }
  if (pathname.startsWith('/admin/posts/')) {
    return 'Editar post';
  }
  return 'Dashboard';
}

export default function AdminLayout() {
  const { userEmail, logout, error, checkAuth } = useAuth();
  const { mode, toggle } = useTheme();
  const { token } = theme.useToken();
  const navigate = useNavigate();
  const location = useLocation();
  const screens = Grid.useBreakpoint();
  const isDesktop = Boolean(screens.md);
  const [drawerOpen, setDrawerOpen] = useState(false);

  const selectedKey =
    NAV_ITEMS.find((item) => item.key === location.pathname)?.key ??
    (location.pathname.startsWith('/admin/posts') ? '/admin/posts' : '/admin');

  const menuItems: MenuProps['items'] = NAV_ITEMS.map((item) => ({
    key: item.key,
    icon: item.icon,
    label: item.label,
  }));

  const handleMenuClick = (key: string) => {
    navigate(key);
    setDrawerOpen(false);
  };

  const userMenuItems: MenuProps['items'] = [
    {
      key: 'email',
      icon: <UserOutlined />,
      label: userEmail ?? 'Usuario',
      disabled: true,
    },
    { type: 'divider' },
    {
      key: 'logout',
      icon: <LogoutOutlined />,
      label: 'Cerrar sesión',
      danger: true,
      onClick: () => {
        logout();
      },
    },
  ];

  const currentLabel = breadcrumbLabel(location.pathname);

  const menuNode = (
    <Menu
      mode="inline"
      selectedKeys={[selectedKey]}
      items={menuItems}
      style={{ flex: 1, borderInlineEnd: 0 }}
      onClick={({ key }) => {
        handleMenuClick(key);
      }}
    />
  );

  return (
    <Layout style={{ minHeight: '100vh' }}>
      <Header
        style={{
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: '0.75rem',
          padding: '0 1rem',
          background: token.colorBgContainer,
          borderBottom: `1px solid ${token.colorBorderSecondary}`,
        }}
      >
        <div style={{ display: 'flex', alignItems: 'center', gap: '0.75rem', minWidth: 0 }}>
          {!isDesktop && (
            <Button
              type="text"
              aria-label="Abrir menú"
              icon={<MenuOutlined />}
              onClick={() => setDrawerOpen((v) => !v)}
            />
          )}
          <Brand size={18} />
        </div>

        <div style={{ display: 'flex', alignItems: 'center', gap: '0.25rem' }}>
          <Button
            type="text"
            aria-label={mode === 'dark' ? 'Cambiar a modo claro' : 'Cambiar a modo oscuro'}
            icon={mode === 'dark' ? <SunOutlined /> : <MoonOutlined />}
            onClick={toggle}
          />
          <Dropdown menu={{ items: userMenuItems }} placement="bottomRight" trigger={['click']}>
            <Button type="text" aria-label={userEmail ?? 'Usuario'} icon={<UserOutlined />}>
              {isDesktop ? (userEmail ?? 'Usuario') : null}
            </Button>
          </Dropdown>
        </div>
      </Header>

      <Layout>
        {isDesktop ? (
          <Sider
            trigger={null}
            width={240}
            style={{
              background: token.colorBgContainer,
              borderInlineEnd: `1px solid ${token.colorBorderSecondary}`,
            }}
          >
            <div style={{ padding: '0.75rem 0' }}>{menuNode}</div>
          </Sider>
        ) : (
          <Drawer
            title={<Brand size={16} />}
            placement="left"
            open={drawerOpen}
            onClose={() => setDrawerOpen(false)}
            styles={{ body: { padding: 0 } }}
          >
            <div style={{ padding: '0.75rem 0' }}>{menuNode}</div>
          </Drawer>
        )}

        <Layout>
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
            <Breadcrumb
              aria-label="breadcrumb"
              style={{ marginBottom: '1rem' }}
              items={[
                { title: 'Admin' },
                { title: currentLabel },
              ]}
            />
            <Outlet />
          </Content>
          <Footer
            style={{
              padding: '0.75rem 1.5rem',
              fontSize: 12,
              color: token.colorTextTertiary,
              background: 'transparent',
            }}
          >
            <Text type="secondary" style={{ fontSize: 12 }}>
              Skribo · panel de administración
            </Text>
          </Footer>
        </Layout>
      </Layout>
    </Layout>
  );
}
