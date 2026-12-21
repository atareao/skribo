import type { RouteObject } from 'react-router-dom';
import { createBrowserRouter, createMemoryRouter, Navigate } from 'react-router-dom';
import { AuthProvider } from './context/AuthContext.tsx';
import SetupWizard from './pages/SetupWizard.tsx';
import AdminGate from './components/AdminGate.tsx';
import Dashboard from './pages/Dashboard.tsx';
import Posts from './pages/Posts.tsx';
import PostNew from './pages/PostNew.tsx';
import PostEdit from './pages/PostEdit.tsx';
import Settings from './pages/Settings.tsx';
import Media from './pages/Media.tsx';

/**
 * Rutas del panel admin (data router).
 *
 * El data router es requisito para `useBlocker` (guard de navegación SPA
 * del editor): solo funciona dentro de un RouterProvider. Se preservan
 * exactamente los paths/semántica previos: `/admin/setup` fuera del gate,
 * layout `/admin` con AuthProvider + AdminGate, índice Dashboard y
 * fallback `*` → /admin. Redirects se carga con `lazy` de react-router
 * para mantener el code-splitting anterior (React.lazy + Suspense).
 */
export const routes: RouteObject[] = [
  { path: '/admin/setup', element: <SetupWizard /> },
  {
    path: '/admin',
    element: (
      <AuthProvider>
        <AdminGate />
      </AuthProvider>
    ),
    children: [
      { index: true, element: <Dashboard /> },
      { path: 'posts', element: <Posts /> },
      { path: 'posts/new', element: <PostNew /> },
      { path: 'posts/:id', element: <PostEdit /> },
      {
        path: 'series',
        lazy: async () => {
          const mod = await import('./pages/SeriesList.tsx');
          return { Component: mod.SeriesList };
        },
      },
      {
        path: 'series/:id',
        lazy: async () => {
          const mod = await import('./pages/SeriesDetail.tsx');
          return { Component: mod.SeriesDetail };
        },
      },
      {
        path: 'episodes',
        lazy: async () => {
          const mod = await import('./pages/EpisodesList.tsx');
          return { Component: mod.EpisodesList };
        },
      },
      {
        path: 'episodes/:id',
        lazy: async () => {
          const mod = await import('./pages/EpisodeEditor.tsx');
          return { Component: mod.default };
        },
      },
      {
        path: 'pages',
        lazy: async () => {
          const mod = await import('./pages/PagesList.tsx');
          return { Component: mod.PagesList };
        },
      },
      {
        path: 'pages/new',
        lazy: async () => {
          const mod = await import('./pages/PageEditor.tsx');
          return { Component: mod.default };
        },
      },
      {
        path: 'pages/:id',
        lazy: async () => {
          const mod = await import('./pages/PageEditor.tsx');
          return { Component: mod.default };
        },
      },
      {
        path: 'comments',
        lazy: async () => {
          const mod = await import('./pages/CommentsDashboard.tsx');
          return { Component: mod.CommentsDashboard };
        },
      },
      { path: 'settings', element: <Settings /> },
      { path: 'media', element: <Media /> },
      {
        path: 'redirects',
        lazy: async () => {
          const mod = await import('./pages/RedirectsList.tsx');
          return { Component: mod.RedirectsList };
        },
      },
      {
        path: 'redirects/new',
        lazy: async () => {
          const mod = await import('./pages/RedirectEditor.tsx');
          return { Component: mod.default };
        },
      },
      {
        path: 'redirects/:id',
        lazy: async () => {
          const mod = await import('./pages/RedirectEditor.tsx');
          return { Component: mod.default };
        },
      },
      {
        path: 'templates',
        lazy: async () => {
          const mod = await import('./pages/TemplatesList.tsx');
          return { Component: mod.default };
        },
      },
      {
        path: 'templates/new',
        lazy: async () => {
          const mod = await import('./pages/TemplateNew.tsx');
          return { Component: mod.default };
        },
      },
      {
        path: 'templates/:name',
        lazy: async () => {
          const mod = await import('./pages/TemplateEdit.tsx');
          return { Component: mod.default };
        },
      },
      {
        path: 'css-themes',
        lazy: async () => {
          const mod = await import('./pages/CssThemesList.tsx');
          return { Component: mod.default };
        },
      },
      {
        path: 'css-themes/new',
        lazy: async () => {
          const mod = await import('./pages/CssThemeNew.tsx');
          return { Component: mod.default };
        },
      },
      {
        path: 'css-themes/:name',
        lazy: async () => {
          const mod = await import('./pages/CssThemeEdit.tsx');
          return { Component: mod.default };
        },
      },
    ],
  },
  { path: '*', element: <Navigate to="/admin" replace /> },
];

/** Router de producción (historial del navegador). */
export function createAppRouter() {
  return createBrowserRouter(routes);
}

/** Router en memoria para tests: mismas rutas, historial aislado. */
export function createMemoryAppRouter(initialEntries: string[] = ['/admin']) {
  return createMemoryRouter(routes, { initialEntries });
}
