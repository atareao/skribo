import { Grid } from 'antd';

/** Punto de corte Mobile-First del panel admin (`md` de Ant Design = 768px). */
export const MOBILE_BREAKPOINT = 768;

/**
 * Hook centralizado de breakpoint del panel admin.
 *
 * Mobile-First: devuelve `true` cuando el viewport es < 768px (`screens.md`
 * no coincide). Se usa para alternar Drawer/Sider, modales a pantalla
 * completa, tablas con scroll controlado y formularios en una columna.
 */
export function useIsMobile(): boolean {
  const screens = Grid.useBreakpoint();
  return !screens.md;
}

export default useIsMobile;
