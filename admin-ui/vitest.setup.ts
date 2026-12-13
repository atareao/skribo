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

// jsdom aporta su propio AbortSignal, pero el Request global (undici de
// Node) exige un AbortSignal de Node: react-router (data router) crea un
// Request con la señal de su AbortController en cada navegación y jsdom
// lo revienta ("Expected signal ... to be an instance of AbortSignal").
// Wrapper solo para tests: quita la señal al construir el Request real y
// la repone como propiedad de instancia. Sin loaders en los tests de
// router, la señal nunca se consume de verdad.
const RealRequest = globalThis.Request;
class CompatRequest extends RealRequest {
  constructor(input: RequestInfo | URL, init?: RequestInit) {
    if (init && typeof init === 'object' && 'signal' in init && init.signal) {
      const { signal, ...rest } = init as RequestInit & { signal: AbortSignal };
      super(input, rest as RequestInit);
      Object.defineProperty(this, 'signal', { value: signal, configurable: true, enumerable: true });
    } else {
      super(input, init);
    }
  }
}
globalThis.Request = CompatRequest as typeof Request;
window.Request = CompatRequest as typeof Request;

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
