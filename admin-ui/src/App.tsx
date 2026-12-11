import SetupWizard from './pages/SetupWizard.tsx';

export default function App() {
  // El enrutado por window.location.pathname es TEMPORAL.
  // Al crecer la aplicación, migrar a react-router.
  if (window.location.pathname.startsWith('/admin/setup')) {
    return <SetupWizard />;
  }

  return (
    <main style={{ padding: '2rem', fontFamily: 'sans-serif' }}>
      <h1>Skribo Admin</h1>
    </main>
  );
}