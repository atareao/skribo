import { vi } from 'vitest';
import '@testing-library/jest-dom';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';

// ---------------------------------------------------------------------------
// Fix global (tests only): estabilizar interacciones Modal/Popconfirm en
// paralelo (issue #91).
//
// Fuente A (eliminada): antd/es/modal/Modal.js:26-41 registra listener
// capture 'click' en document.documentElement (getClickPosition) que programa
// setTimeout(100ms) por click (origen zoom). Se bloquea solo ese registro.
// Evidencia: en jsdom vitest probe -> AnimationEvent/TransitionEvent no
// definidos en window; 'animation'/'transition' sí en div.style. rc-motion
// (es/util/motion.js) borra claves sin prefijo cuando Event no está en win,
// pero el rAF residual proviene de useStepQueue/useNextFrame (PREPARE->PREPARED)
// y no se pudo neutralizar sin romper tests legacy (shim rAF / mock inerte).
// ---------------------------------------------------------------------------

// (A) Bloquea getClickPosition (Modal.js:39-41)
const origDocElAddEventListener = document.documentElement.addEventListener.bind(
  document.documentElement,
);
document.documentElement.addEventListener = ((
  type: string,
  listener: EventListenerOrEventListenerObject,
  options?: boolean | AddEventListenerOptions,
) => {
  if (type === 'click' && options === true) {
    const fn = typeof listener === 'function' ? listener : (listener as EventListenerObject)?.handleEvent;
    const src = typeof fn === 'function' ? Function.prototype.toString.call(fn) : '';
    if (src.includes('mousePosition')) {
      return;
    }
  }
  return origDocElAddEventListener(type, listener, options);
}) as typeof document.documentElement.addEventListener;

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
