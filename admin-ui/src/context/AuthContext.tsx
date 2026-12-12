import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import type { ReactNode } from 'react';
import { setUnauthorizedHandler } from '../api/client';

export interface AuthContextValue {
  userEmail: string | null;
  loading: boolean;
  error: string | null;
  logout: () => void;
  checkAuth: () => Promise<void>;
}

const AuthContext = createContext<AuthContextValue | undefined>(undefined);

interface AuthProviderProps {
  children: ReactNode;
}

interface MeResponse {
  email?: string;
}

const AUTH_ERROR_MESSAGE = 'No se pudo comprobar la sesión. Inténtalo de nuevo.';

function isAbortError(error: unknown): boolean {
  return (
    error instanceof DOMException && error.name === 'AbortError'
  ) || (error instanceof Error && error.name === 'AbortError');
}

export function AuthProvider({ children }: AuthProviderProps) {
  const [userEmail, setUserEmail] = useState<string | null>(null);
  const [loading, setLoading] = useState<boolean>(true);
  const [error, setError] = useState<string | null>(null);

  const requestIdRef = useRef(0);
  const controllerRef = useRef<AbortController | null>(null);
  const hasCompletedInitialRef = useRef(false);

  // --- NUEVO: suscribirse al handler global de 401/403 ---
  useEffect(() => {
    setUnauthorizedHandler(() => {
      setUserEmail(null);
      setError(null);
    });
    return () => setUnauthorizedHandler(null);
  }, []);
  // ----------------------------------------------------

  const checkAuth = useCallback(async (): Promise<void> => {
    const requestId = requestIdRef.current + 1;
    requestIdRef.current = requestId;

    // Última petición gana: cancela cualquier comprobación anterior en vuelo.
    controllerRef.current?.abort();
    const controller = new AbortController();
    controllerRef.current = controller;
    const { signal } = controller;
    const isLatest = (): boolean =>
      requestIdRef.current === requestId && !signal.aborted;

    // Solo la carga inicial pone `loading=true`; un refresco manual
    // mantiene el layout montado (loading ya es false).
    if (!hasCompletedInitialRef.current) {
      setLoading(true);
    }

    try {
      const response = await fetch('/api/admin/me', {
        credentials: 'include',
        headers: { Accept: 'application/json' },
        signal,
      });

      if (!isLatest()) {
        return;
      }

      // 401/403: sin sesión -> Login (limpia el usuario conocido).
      if (response.status === 401 || response.status === 403) {
        setUserEmail(null);
        setError(null);
        return;
      }

      // Otros errores (5xx, etc.): no forzar logout visual; exponer error
      // y conservar el email conocido si lo había.
      if (!response.ok) {
        setError(AUTH_ERROR_MESSAGE);
        return;
      }

      const data = (await response.json()) as MeResponse;

      if (!isLatest()) {
        return;
      }

      if (typeof data.email !== 'string' || data.email.length === 0) {
        setError(AUTH_ERROR_MESSAGE);
        return;
      }

      setUserEmail(data.email);
      setError(null);
    } catch (caught) {
      if (signal.aborted || !isLatest() || isAbortError(caught)) {
        return;
      }
      // Error de red / cuerpo no-JSON: no forzar logout visual.
      setError(AUTH_ERROR_MESSAGE);
    } finally {
      // Solo la petición más reciente cierra la carga inicial; evita la
      // carrera de `loading` con varias peticiones en vuelo.
      if (requestIdRef.current === requestId && !hasCompletedInitialRef.current) {
        hasCompletedInitialRef.current = true;
        setLoading(false);
      }
      if (controllerRef.current === controller) {
        controllerRef.current = null;
      }
    }
  }, []);

  const logout = useCallback((): void => {
    window.location.href = '/auth/oidc/logout';
  }, []);

  useEffect(() => {
    void checkAuth();
    return () => {
      controllerRef.current?.abort();
    };
  }, [checkAuth]);

  const value = useMemo<AuthContextValue>(
    () => ({ userEmail, loading, error, logout, checkAuth }),
    [userEmail, loading, error, logout, checkAuth],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

// eslint-disable-next-line react-refresh/only-export-components
export function useAuth(): AuthContextValue {
  const context = useContext(AuthContext);
  if (context === undefined) {
    throw new Error('useAuth debe usarse dentro de un AuthProvider');
  }
  return context;
}
