import userEvent from '@testing-library/user-event';

// Factory compartida para tests de interacción Modal/Popconfirm.
// Usa delay: null para evitar saltos de macrotarea reales por cada paso de
// user-event (issue #91: flakiness por timers reales bajo contención paralela).
// user-event v14.5.2 sop delay:null; sin él cada pointer/key event programa
// setTimeout reales que compiten con rc-motion de antd y alargan el testTimeout.
export function setupUser() {
  return userEvent.setup({ delay: null });
}
