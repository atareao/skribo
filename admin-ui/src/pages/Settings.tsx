import { SettingsForm } from '../components/SettingsForm.tsx';

/**
 * Página `/admin/settings`: ajustes del sitio (T8.11).
 * Delega en `SettingsForm` (React Query, secciones lógicas, secretos
 * enmascarados y pruebas de integración).
 */
export default function Settings() {
  return <SettingsForm />;
}
