import { vi } from 'vitest';
import '@testing-library/jest-dom';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';

class ResizeObserverMock {
  observe = vi.fn();
  unobserve = vi.fn();
  disconnect = vi.fn();
}

function createMatchMediaMock() {
  return vi.fn().mockImplementation((query: string) => ({
    matches: false,
    media: query,
    onchange: null,
    addListener: vi.fn(),
    removeListener: vi.fn(),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    dispatchEvent: vi.fn(),
  }));
}

const matchMediaMock = createMatchMediaMock();

Object.defineProperty(window, 'matchMedia', {
  writable: true,
  configurable: true,
  value: matchMediaMock,
});

Object.defineProperty(window, 'ResizeObserver', {
  writable: true,
  configurable: true,
  value: ResizeObserverMock,
});

vi.stubGlobal('matchMedia', matchMediaMock);
vi.stubGlobal('ResizeObserver', ResizeObserverMock);

// Limpieza automática entre tests (evita restos de Drawer/Dropdown portales
// de tests anteriores que contaminan consultas por texto/rol).
afterEach(() => {
  cleanup();
  window.localStorage.clear();
  const mock = createMatchMediaMock();
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    configurable: true,
    value: mock,
  });
  vi.stubGlobal('matchMedia', mock);
  vi.stubGlobal('ResizeObserver', ResizeObserverMock);
});
