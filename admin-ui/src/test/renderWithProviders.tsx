import { render } from '@testing-library/react';
import type { RenderOptions, RenderResult } from '@testing-library/react';
import type { ReactElement } from 'react';
import { ThemeProvider } from '../theme/ThemeContext.tsx';

/**
 * Render envolviendo en ThemeProvider (ConfigProvider antd con marca teal
 * y locale esES). Centraliza el provider para que ningún test renderice
 * el shell/páginas sin tema. El Router/Auth se añaden en cada test cuando
 * el componente bajo prueba los necesita (useNavigate/useAuth).
 */
export function renderWithProviders(
  ui: ReactElement,
  options?: RenderOptions,
): RenderResult {
  return render(<ThemeProvider>{ui}</ThemeProvider>, options);
}
