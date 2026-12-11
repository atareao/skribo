import { Layout, Menu, Drawer, Button, Typography } from 'antd'
import { MenuOutlined } from '@ant-design/icons'
import { useState } from 'react'

const { Header, Sider, Content } = Layout

export default function App() {
  const [collapsed, setCollapsed] = useState(false)
  const [mobileOpen, setMobileOpen] = useState(false)

  return (
    <Layout style={{ minHeight: '100vh' }}>
      <Header style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', padding: '0 24px' }}>
        <div style={{ display: 'flex', alignItems: 'center', gap: 16 }}>
          <Button type="text" icon={<MenuOutlined />} onClick={() => setMobileOpen(true)} style={{ display: 'none' }}>
            Menú
          </Button>
          <Typography.Title level={4} style={{ margin: 0 }}>
            Skribo Admin
          </Typography.Title>
        </div>
      </Header>
      <Layout>
        <Drawer
          title="Menú"
          placement="left"
          open={mobileOpen}
          onClose={() => setMobileOpen(false)}
          style={{ width: 280 }}
        >
          <Menu mode="inline" items={[]} />
        </Drawer>
        <Sider
          collapsible
          collapsed={collapsed}
          onCollapse={setCollapsed}
          trigger={null}
          style={{ flexShrink: 0 }}
        >
          <Menu mode="inline" items={[]} />
        </Sider>
        <Layout>
          <Content style={{ padding: 24, background: '#fff', minHeight: 280 }}>
            <Typography.Paragraph>Panel de administración - Esqueleto inicial</Typography.Paragraph>
          </Content>
        </Layout>
      </Layout>
    </Layout>
  )
}
