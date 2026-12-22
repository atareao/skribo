import { useState } from 'react';
import {
  Alert,
  Button,
  Drawer,
  Dropdown,
  Layout,
  Menu,
  Tooltip,
  Typography,
  theme,
} from 'antd';
import type { MenuProps } from 'antd';
import {
  BgColorsOutlined,
  DashboardOutlined,
  FileTextOutlined,
  LayoutOutlined,
  LogoutOutlined,
  MenuFoldOutlined,
  MenuOutlined,
  MenuUnfoldOutlined,
  MoonOutlined,
  PictureOutlined,
  SettingOutlined,
  SunOutlined,
  SwapOutlined,
  UserOutlined,
  CommentOutlined,
  ProfileOutlined,
} from '@ant-design/icons';
import { Outlet, useLocation, useNavigate } from 'react-router-dom';
import { useAuth } from '../context/AuthContext.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { useTheme } from '../theme/ThemeContext.tsx';
import Brand from './Brand.tsx';
import { version } from '../../package.json';

const { Sider, Content } = Layout;
const { Text } = Typography;

export const APP_VERSION = `v${version}`;

interface NavItem {
  key: string;
  label: string;
  icon: React.ReactNode;
}

const NAV_ITEMS: NavItem[] = [
  { key: '/admin', label: 'Dashboard', icon: <DashboardOutlined /> },
  { key: '/admin/posts', label: 'Posts', icon: <FileTextOutlined /> },
  { key: '/admin/series', label: 'Series', icon: <ProfileOutlined /> },
  { key: '/admin/media', label: 'Medios', icon: <PictureOutlined /> },
  { key: '/admin/pages', label: 'Páginas', icon: <FileTextOutlined /> },
  { key: '/admin/comments', label: 'Comentarios', icon: <CommentOutlined /> },
  { key: '/admin/redirects', label: 'Redirecciones', icon: <SwapOutlined /> },
  { key: '/admin/templates', label: 'Plantillas', icon: <LayoutOutlined /> },
  { key: '/admin/css-themes', label: 'Temas CSS', icon: <BgColorsOutlined /> },
  { key: '/admin/settings', label: 'Settings', icon: <SettingOutlined /> },
];

export interface SidebarFooterProps {
  /** Sidebar colapsado (solo escritorio): controles en modo icono, sin textos ni versión. */
  collapsed?: boolean;
  /** Si se pasa, muestra el botón para contraer/expandir el sidebar. */
  onToggleCollapse?: () => void;
}

/**
 * Controles al pie del sidebar/drawer: tema, menú de usuario (email + logout),
 * colapso (escritorio) y versión.
 */
function SidebarFooter({ collapsed = false, onToggleCollapse }: SidebarFooterProps) {
  const { userEmail, logout } = useAuth();
  const { mode, toggle } = useTheme();
  const { token } = theme.useToken();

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

  const controlStyle = collapsed
    ? undefined
    : { display: 'flex', alignItems: 'center', justifyContent: 'flex-start', gap: '0.5rem' };

  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: token.marginXS,
        padding: collapsed ? '0.75rem 0.25rem' : '0.75rem',
        borderTop: `1px solid ${token.colorBorderSecondary}`,
        alignItems: collapsed ? 'center' : 'stretch',
      }}
    >
      <Tooltip title={collapsed ? (mode === 'dark' ? 'Cambiar a modo claro' : 'Cambiar a modo oscuro') : undefined} placement="right">
        <Button
          type="text"
          aria-label={mode === 'dark' ? 'Cambiar a modo claro' : 'Cambiar a modo oscuro'}
          icon={mode === 'dark' ? <SunOutlined /> : <MoonOutlined />}
          onClick={toggle}
          style={controlStyle}
        />
      </Tooltip>
      <Tooltip title={collapsed ? (userEmail ?? 'Usuario') : undefined} placement="right">
        <Dropdown menu={{ items: userMenuItems }} placement={collapsed ? 'topRight' : 'topLeft'} trigger={['click']}>
          <Button
            type="text"
            aria-label={userEmail ?? 'Usuario'}
            icon={<UserOutlined />}
            style={controlStyle}
          >
            {collapsed ? null : (
              <span
                style={{
                  overflow: 'hidden',
                  textOverflow: 'ellipsis',
                  whiteSpace: 'nowrap',
                  maxWidth: '10rem',
                }}
              >
                {userEmail ?? 'Usuario'}
              </span>
            )}
          </Button>
        </Dropdown>
      </Tooltip>
      {onToggleCollapse ? (
        <Tooltip title={collapsed ? 'Expandir menú lateral' : 'Contraer menú lateral'} placement="right">
          <Button
            type="text"
            aria-label={collapsed ? 'Expandir menú lateral' : 'Contraer menú lateral'}
            icon={collapsed ? <MenuUnfoldOutlined /> : <MenuFoldOutlined />}
            onClick={onToggleCollapse}
            style={controlStyle}
          />
        </Tooltip>
      ) : null}
      {collapsed ? null : (
        <Text type="secondary" style={{ fontSize: 12, textAlign: 'center' }}>
          {APP_VERSION}
        </Text>
      )}
    </div>
  );
}

export default function AdminLayout() {
  const { error, checkAuth } = useAuth();
  const { token } = theme.useToken();
  const navigate = useNavigate();
  const location = useLocation();
  const isMobile = useIsMobile();
  const isDesktop = !isMobile;
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [collapsed, setCollapsed] = useState(false);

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

  const renderMenu = (inlineCollapsed: boolean) => (
    <Menu
      mode="inline"
      inlineCollapsed={inlineCollapsed}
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
      {isDesktop ? (
        <Sider
          trigger={null}
          collapsible
          collapsed={collapsed}
          onCollapse={(value) => setCollapsed(value)}
          width={240}
          style={{
            background: token.colorBgContainer,
            borderInlineEnd: `1px solid ${token.colorBorderSecondary}`,
            position: 'sticky',
            top: 0,
            height: '100vh',
          }}
        >
          <div style={{ display: 'flex', flexDirection: 'column', height: '100%' }}>
            <div
              style={{
                padding: collapsed ? '0.75rem 0' : '0.75rem 1rem',
                display: 'flex',
                justifyContent: collapsed ? 'center' : 'flex-start',
                borderBottom: `1px solid ${token.colorBorderSecondary}`,
              }}
            >
              <Brand size={18} collapsed={collapsed} />
            </div>
            <div style={{ flex: 1, padding: '0.75rem 0', overflowY: 'auto' }}>
              {renderMenu(collapsed)}
            </div>
            <SidebarFooter collapsed={collapsed} onToggleCollapse={() => setCollapsed((v) => !v)} />
          </div>
        </Sider>
      ) : (
        <Drawer
          title={<Brand size={16} />}
          placement="left"
          width={280}
          open={drawerOpen}
          onClose={() => setDrawerOpen(false)}
          styles={{ body: { padding: 0, display: 'flex', flexDirection: 'column' } }}
        >
          <div style={{ flex: 1, padding: '0.75rem 0' }}>{renderMenu(false)}</div>
          <SidebarFooter />
        </Drawer>
      )}

      <Layout style={{ minWidth: 0 }}>
        <Content style={{ padding: isDesktop ? '1.5rem' : '1rem', minWidth: 0 }}>
          {!isDesktop && (
            <div style={{ marginBottom: '1rem' }}>
              <Button
                type="text"
                aria-label="Abrir menú"
                icon={<MenuOutlined />}
                onClick={() => setDrawerOpen(true)}
              />
            </div>
          )}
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
