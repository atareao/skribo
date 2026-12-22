import userEvent from '@testing-library/user-event';

// Factory compartida para tests de interacción Modal/Popconfirm.
// Usa delay: null para evitar saltos de macrotarea reales por cada paso de
// user-event (issue #91: flakiness por timers reales bajo contención paralela).
// user-event v14.5.2 soporta delay:null; sin él cada pointer/key event programa
// setTimeout reales que compiten con rc-motion de antd y alargan el testTimeout.
type SetupOptions = Omit<NonNullable<Parameters<typeof userEvent.setup>[0]>, 'delay'>;

// Admite overrides puntuales (e.g., advanceTimers), con delay fijado a null
// por diseño — issue #91.
export function setupUser(options?: SetupOptions) {
  return userEvent.setup({ delay: null, ...options });
}
