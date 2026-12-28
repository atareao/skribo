import { vi } from 'vitest';
import '@testing-library/jest-dom/vitest';
import { cleanup } from '@testing-library/react';
import { afterEach } from 'vitest';

// jsdom >=26 rompe el feature-detect de transiciones de rc-motion
// (es/util/motion.js) y altera el timing de cierre de Modal/Popconfirm/message.
// Dos vías: (1) jsdom >=26 define TransitionEvent/AnimationEvent en window, así
// que rc-motion conserva la clave sin prefijo del mapa de eventos; (2) jsdom
// >=26 expone propiedades prefijadas (WebkitTransition, ...) en
// CSSStyleDeclaration.prototype y rc-motion las detecta con `styleProp in style`
// activando supportTransition — pero jsdom nunca dispara transitionend/
// animationend, así que los leave se quedan colgados. Tests y estabilización de
// #91 se calibraron con jsdom 25 (sin soporte de transición); se neutralizan
// ambas vías para restaurarlo.
Reflect.deleteProperty(window, 'TransitionEvent');
Reflect.deleteProperty(window, 'AnimationEvent');
{
  const styleProto = Object.getPrototypeOf(document.createElement('div').style);
  for (const p of [
    'WebkitTransition',
    'MozTransition',
    'msTransition',
    'OTransition',
    'WebkitAnimation',
    'MozAnimation',
    'msAnimation',
    'OAnimation',
  ]) {
    Reflect.deleteProperty(styleProto, p);
  }
}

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

// antd inyecta sus reglas CSS vía @ant-design/cssinjs como <style> con
// marca data-rc-order. jsdom parsea cada regla (motor nwsapi) y resuelve
// la cascada en cada getComputedStyle; con las cientos de reglas de antd
// ese coste síncrono dominaba los tests bajo contención paralela (issue
// #91; perfil V8: compile/match de nwsapi ≈70% del CPU). Los tests no
// necesitan el CSS de antd (jsdom no tiene layout), así que se neutraliza
// la inyección de contenido de esos <style>. cssinjs rellena el contenido
// por dos vías (injectCSS y updateCSS -> existNode.innerHTML, que vuelve
// a poner reglas en nodos vivos entre tests) y ambas pasan por el setter
// innerHTML; se anula solo para <style> con marca rc. La inserción del
// nodo se conserva intacta (syncRealContainer la necesita) y el
// getComputedStyle real (inline + defaults) queda barato y fiel.
const isRcStyle = (n: Node): boolean =>
  n.nodeName === 'STYLE' &&
  ((n as Element).hasAttribute('data-rc-order') ||
    (n as Element).hasAttribute('data-rc-util-key'));
const innerHost: Node | Element = Object.getOwnPropertyDescriptor(Node.prototype, 'innerHTML')
  ? Node.prototype
  : Element.prototype;
const innerHTMLDesc = Object.getOwnPropertyDescriptor(innerHost, 'innerHTML');
if (innerHTMLDesc?.set) {
  const origSetInnerHTML = innerHTMLDesc.set;
  Object.defineProperty(innerHost, 'innerHTML', {
    ...innerHTMLDesc,
    set(this: Node, value: string) {
      if (isRcStyle(this)) return;
      origSetInnerHTML.call(this, value);
    },
  });
}

// RTL (getByRole) excluye elementos ocultos recorriendo cada ancestro y
// comprobando getComputedStyle().display === 'none' (role-helpers.js:
// isSubtreeInaccessible). Los popups/dropdowns cerrados de antd conservan
// en el DOM la clase leavedClassName `ant-<componente>-hidden` y su CSS
// declara display:none. Como bloqueamos el contenido de esos <style>,
// ese senal se pierde; se reproduce aqui: si el elemento o algun
// ancestro tiene una clase que matchea ant-*-hidden, se reporta
// display 'none'. Es el unico efecto visible de las reglas de antd del
// que dependen los tests (verificado A/B: sin este wrapper fallan los
// tests de Popconfirm de TemplateEdit y CssThemeEdit).
const HIDDEN_CLASS_RE = /(^|\s)ant-[\w-]+-hidden(\s|$)/;
const originalGetComputedStyle = window.getComputedStyle;
const patchedGetComputedStyle = (target: Element, pseudoElt?: string | null): CSSStyleDeclaration => {
  const computed = originalGetComputedStyle.call(window, target, pseudoElt ?? undefined);
  for (let node: Element | null = target; node !== null; node = node.parentElement) {
    if (HIDDEN_CLASS_RE.test(node.getAttribute('class') ?? '')) {
      return new Proxy(computed, {
        get(t, prop) {
          if (prop === 'display') return 'none';
          const value = Reflect.get(t, prop, t);
          return typeof value === 'function' ? value.bind(t) : value;
        },
      });
    }
  }
  return computed;
};
window.getComputedStyle = patchedGetComputedStyle as typeof window.getComputedStyle;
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

// setImmediate es global en el runtime Node de vitest, pero no está en los
// tipos DOM del proyecto (lib ES2020/DOM, sin @types/node). Se accede vía
// globalThis con cast para drenar el scheduler de React sin romper tsc.
const nextImmediate = (): Promise<void> =>
  new Promise<void>((resolve) =>
    (globalThis as unknown as { setImmediate: (cb: () => void) => void }).setImmediate(resolve),
  );

// Limpieza automática entre tests (evita restos de Drawer/Dropdown portales
// de tests anteriores que contaminan consultas por texto/rol).
afterEach(async () => {
  cleanup();
  // Import dinámico: un import estático aquí se hoistearía por encima de la
  // interceptación de addEventListener de este mismo fichero y antd se
  // evaluaría antes de instalarla (issue #91: timers de 100ms de nuevo).
  const { message } = await import('antd');
  message.destroy();
  window.localStorage.clear();
  const mock = createMatchMediaMock();
  Object.defineProperty(window, 'matchMedia', {
    writable: true,
    configurable: true,
    value: mock,
  });
  vi.stubGlobal('matchMedia', mock);
  vi.stubGlobal('ResizeObserver', ResizeObserverMock);
  // Drenar el scheduler de React (setImmediate) y los rAF de rc-motion mientras
  // jsdom sigue vivo, para que su callback no ejecute tras el teardown del
  // entorno (issue #97: uncaught 'window is not defined' bajo paralelismo).
  await nextImmediate();
  if (typeof requestAnimationFrame === 'function') {
    await new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  }
  await nextImmediate();
});
