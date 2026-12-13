import { lazy, Suspense } from 'react';
import { Routes, Route, Navigate } from 'react-router-dom';
import { AuthProvider } from './context/AuthContext.tsx';
import SetupWizard from './pages/SetupWizard.tsx';
import AdminGate from './components/AdminGate.tsx';
import Dashboard from './pages/Dashboard.tsx';
import Posts from './pages/Posts.tsx';
import PostNew from './pages/PostNew.tsx';
import PostEdit from './pages/PostEdit.tsx';
import Settings from './pages/Settings.tsx';
import Media from './pages/Media.tsx';

const Redirects = lazy(() => import('./pages/Redirects.tsx'));

function AdminNotFound() {
  return <Navigate to="/admin" replace />;
}

export default function App() {
  return (
    <Routes>
      <Route path="/admin/setup" element={<SetupWizard />} />
      <Route
        path="/admin"
        element={
          <AuthProvider>
            <AdminGate />
          </AuthProvider>
        }
      >
        <Route index element={<Dashboard />} />
        <Route path="posts" element={<Posts />} />
        <Route path="posts/new" element={<PostNew />} />
        <Route path="posts/:id" element={<PostEdit />} />
        <Route path="settings" element={<Settings />} />
        <Route path="media" element={<Media />} />
        <Route
          path="redirects"
          element={
            <Suspense fallback={null}>
              <Redirects />
            </Suspense>
          }
        />
      </Route>
      <Route path="*" element={<AdminNotFound />} />
    </Routes>
  );
}