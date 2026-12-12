import { theme as antdTheme } from 'antd';
import type { ThemeConfig } from 'antd';

export const BRAND_COLOR = '#0d9488';
export const THEME_STORAGE_KEY = 'skribo-admin-theme';

export type ThemeMode = 'light' | 'dark';

const brandToken: ThemeConfig['token'] = {
  colorPrimary: BRAND_COLOR,
  colorInfo: BRAND_COLOR,
  colorSuccess: BRAND_COLOR,
  borderRadius: 8,
  fontFamily:
    "system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif",
  fontSize: 14,
  controlHeight: 36,
};

const brandComponents: ThemeConfig['components'] = {
  Layout: {
    headerHeight: 56,
    headerPadding: '0 16px',
  },
  Menu: {
    itemBorderRadius: 6,
  },
  Card: {
    headerFontSize: 16,
  },
  Button: {
    fontWeight: 500,
  },
};

export const lightTheme: ThemeConfig = {
  token: brandToken,
  components: brandComponents,
};

export const darkTheme: ThemeConfig = {
  algorithm: antdTheme.darkAlgorithm,
  token: brandToken,
  components: brandComponents,
};

export function getThemeForMode(mode: ThemeMode): ThemeConfig {
  return mode === 'dark' ? darkTheme : lightTheme;
}

/**
 * Modo inicial: preferencia guardada válida; si no hay preferencia guardada
 * o el valor guardado es inválido, oscuro por defecto.
 */
export function resolveInitialMode(): ThemeMode {
  try {
    const stored = window.localStorage.getItem(THEME_STORAGE_KEY);
    if (stored === 'light' || stored === 'dark') {
      return stored;
    }
  } catch {
    // localStorage no disponible: oscuro por defecto.
  }
  return 'dark';
}
