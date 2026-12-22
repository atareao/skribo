import { useState } from 'react';
import { RouterProvider } from 'react-router-dom';
import { createAppRouter } from './router.tsx';

export interface AppProps {
  /**
   * Router a montar. Por defecto se crea el router de navegador una sola
   * vez por montaje; los tests pasan un router en memoria
   * (`createMemoryAppRouter` de `./router.tsx`).
   */
  router?: ReturnType<typeof createAppRouter>;
}

export default function App({ router: routerProp }: AppProps) {
  const [router] = useState(() => routerProp ?? createAppRouter());
  return <RouterProvider router={router} />;
}
