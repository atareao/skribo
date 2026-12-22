import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
} from 'react';
import type { ReactNode } from 'react';
import { ConfigProvider } from 'antd';
import esES from 'antd/locale/es_ES';
import {
  THEME_STORAGE_KEY,
  getThemeForMode,
  resolveInitialMode,
} from './tokens.ts';
import type { ThemeMode } from './tokens.ts';

export interface ThemeContextValue {
  mode: ThemeMode;
  toggle: () => void;
}

const ThemeContext = createContext<ThemeContextValue | undefined>(undefined);

export interface ThemeProviderProps {
  children: ReactNode;
}

/**
 * Fondo del `body` por modo: `colorBgLayout` de Ant Design
 * (oscuro `#000000`, claro `#f5f5f5`). Sin esto, el margen por defecto
 * del navegador (8px) se ve como un marco blanco alrededor de la app
 * en modo oscuro.
 */
const BODY_BACKGROUND: Record<ThemeMode, string> = {
  light: '#f5f5f5',
  dark: '#000000',
};

export function ThemeProvider({ children }: ThemeProviderProps) {
  const [mode, setMode] = useState<ThemeMode>(resolveInitialMode);

  useEffect(() => {
    const { body } = document;
    body.style.margin = '0';
    body.style.background = BODY_BACKGROUND[mode];
    body.style.minHeight = '100vh';
    body.style.colorScheme = mode;
  }, [mode]);

  const toggle = useCallback(() => {
    const next: ThemeMode = mode === 'light' ? 'dark' : 'light';
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, next);
    } catch {
      // persistencia best-effort
    }
    setMode(next);
  }, [mode]);

  const value = useMemo<ThemeContextValue>(() => ({ mode, toggle }), [mode, toggle]);

  return (
    <ThemeContext.Provider value={value}>
      <ConfigProvider locale={esES} theme={getThemeForMode(mode)}>
        {children}
      </ConfigProvider>
    </ThemeContext.Provider>
  );
}

// eslint-disable-next-line react-refresh/only-export-components
export function useTheme(): ThemeContextValue {
  const context = useContext(ThemeContext);
  if (context === undefined) {
    throw new Error('useTheme debe usarse dentro de un ThemeProvider');
  }
  return context;
}
