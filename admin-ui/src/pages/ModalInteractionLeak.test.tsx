import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import { setupUser } from '../test-utils/user';
import { Modal, Popconfirm } from 'antd';
import { useState } from 'react';

type PendingTimer = { id: ReturnType<typeof setTimeout>; delay: number };

function installPendingWorkSentinel() {
  const realSetTimeout = window.setTimeout.bind(window);
  const realClearTimeout = window.clearTimeout.bind(window);
  const realRaf = window.requestAnimationFrame.bind(window);
  const realCaf = window.cancelAnimationFrame.bind(window);

  const pendingTimeouts = new Map<ReturnType<typeof setTimeout>, PendingTimer>();
  const pendingRafs = new Set<number>();

  window.setTimeout = ((handler: TimerHandler, timeout?: number, ...args: unknown[]) => {
    const delay = typeof timeout === 'number' ? timeout : 0;
    // wrapped lee el id antes de asignarse (inicialización circular con la
    // cerradura), por eso el ref mutable en vez de const.
    const ref: { id?: ReturnType<typeof setTimeout> } = {};
    const wrapped = () => {
      if (ref.id !== undefined) pendingTimeouts.delete(ref.id);
      if (typeof handler === 'function') {
        (handler as (...a: unknown[]) => void)(...args);
      }
    };
    ref.id = realSetTimeout(wrapped as TimerHandler, delay);
    pendingTimeouts.set(ref.id, { id: ref.id, delay });
    return ref.id;
  }) as typeof window.setTimeout;

  window.clearTimeout = ((id: ReturnType<typeof setTimeout>) => {
    pendingTimeouts.delete(id);
    return realClearTimeout(id);
  }) as typeof window.clearTimeout;

  window.requestAnimationFrame = ((cb: FrameRequestCallback) => {
    const ref: { id?: number } = {};
    const wrapped: FrameRequestCallback = (ts) => {
      if (ref.id !== undefined) pendingRafs.delete(ref.id);
      cb(ts);
    };
    ref.id = realRaf(wrapped);
    pendingRafs.add(ref.id);
    return ref.id;
  }) as typeof window.requestAnimationFrame;

  window.cancelAnimationFrame = ((id: number) => {
    pendingRafs.delete(id);
    return realCaf(id);
  }) as typeof window.cancelAnimationFrame;

  return {
    snapshot() {
      return {
        pendingTimeouts: [...pendingTimeouts.values()],
        pendingRafCount: pendingRafs.size,
      };
    },
    restore() {
      window.setTimeout = realSetTimeout as typeof window.setTimeout;
      window.clearTimeout = realClearTimeout as typeof window.clearTimeout;
      window.requestAnimationFrame = realRaf as typeof window.requestAnimationFrame;
      window.cancelAnimationFrame = realCaf as typeof window.cancelAnimationFrame;
      for (const { id } of pendingTimeouts.values()) realClearTimeout(id);
      for (const id of pendingRafs) realCaf(id);
      pendingTimeouts.clear();
      pendingRafs.clear();
    },
  };
}

function PopconfirmHarness({ onConfirm }: { onConfirm: () => void }) {
  return (
    <Popconfirm title="¿Seguro?" okText="Sí" cancelText="No" onConfirm={onConfirm}>
      <button type="button">Abrir popconfirm</button>
    </Popconfirm>
  );
}

function ModalHarness() {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Abrir modal
      </button>
      <Modal
        title="Modal de prueba"
        open={open}
        onOk={() => setOpen(false)}
        onCancel={() => setOpen(false)}
        okText="Aceptar"
        cancelText="Cancelar"
      >
        <p>Contenido del modal</p>
      </Modal>
    </>
  );
}

describe('regresión: interacción Modal/Popconfirm no deja trabajo real pendiente', () => {
  let sentinel: ReturnType<typeof installPendingWorkSentinel>;

  afterEach(() => {
    sentinel?.restore();
    cleanup();
  });

  it('Popconfirm: tras confirmar con user-event no quedan timers/rAF pendientes', async () => {
    sentinel = installPendingWorkSentinel();
    const user = setupUser();
    const onConfirm = vi.fn();

    render(<PopconfirmHarness onConfirm={onConfirm} />);

    await user.click(screen.getByRole('button', { name: 'Abrir popconfirm' }));
    expect(await screen.findByText('¿Seguro?')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Sí' }));
    await waitFor(() => {
      expect(onConfirm).toHaveBeenCalledTimes(1);
    });
    // Asiento: esperar a que la interacción quede completada (popconfirm cerrado),
    // igual que hacen los tests reales de la suite. Un frame rAF transitorio en
    // plena animación es legítimo; la fuga que se caza es la que sobrevive al
    // asiento (p. ej. el timer de 100ms de getClickPosition si reapareciera).
    // Antd mantiene el nodo en DOM durante el cierre (clase ant-popover-hidden);
    // la señal determinista es la clase hidden, no la ausencia del nodo.
    await waitFor(() => {
      const title = screen.queryByText('¿Seguro?');
      if (!title) return; // desmontado: cerrado
      const popover = title.closest('.ant-popover');
      expect(popover?.className).toContain('ant-popover-hidden');
    });
    // Drenar rAFs transitorios que rc-motion pueda haber encolado en el último frame.
    await new Promise<void>((r) => requestAnimationFrame(() => requestAnimationFrame(() => r())));

    const { pendingTimeouts, pendingRafCount } = sentinel.snapshot();
    const pendingTimerDelays = pendingTimeouts.map((t) => t.delay);

    // Invariante (issue #91): tras asentarse la interacción no queda trabajo real
    // pendiente (timers/rAF). delay:null en user-event elimina saltos de macrotarea
    // reales por paso; un frame en plena animación es transitorio legítimo, pero no
    // debe sobrevivir al asiento. El sentinel detecta fugas como el timer de 100ms
    // de getClickPosition (Modal.js) si la interceptación desapareciera.
    expect(
      { pendingTimerCount: pendingTimeouts.length, pendingTimerDelays, pendingRafCount },
      'no debe quedar trabajo real (timers/rAF) pendiente tras asentar el Popconfirm',
    ).toEqual({ pendingTimerCount: 0, pendingTimerDelays: [], pendingRafCount: 0 });
  });

  it('Modal: tras abrir y cerrar con user-event no quedan timers/rAF pendientes', async () => {
    sentinel = installPendingWorkSentinel();
    const user = setupUser();

    render(<ModalHarness />);

    await user.click(screen.getByRole('button', { name: 'Abrir modal' }));
    expect(await screen.findByText('Contenido del modal')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Aceptar' }));

    // Asiento: esperar a que el Modal quede cerrado antes del snapshot.
    // Antd v6 deja el .ant-modal-wrap con style.display='none' después del cierre.
    // Usamos esa señal determinista en lugar de getComputedStyle (no disponible en jsdom).
    await waitFor(() => {
      const content = screen.queryByText('Contenido del modal');
      if (!content) return; // desmontado: cerrado
      const wrap = content.closest('.ant-modal-wrap') as HTMLElement | null;
      if (!wrap) return; // sin wrap: cerrado
      // jsdom no soporta getComputedStyle, pero element.style.display sí devuelve
      // el inline style que antd pone: "display: none;" tras el cierre.
      if (wrap.style.display === 'none') return; // cerrado
      return false; // aún visible, retry
    });
    // Drenar rAFs transitorios que rc-motion haya encolado en el último frame.
    await new Promise<void>((r) => {
      requestAnimationFrame(() => requestAnimationFrame(() => r()));
    });

    const { pendingTimeouts, pendingRafCount } = sentinel.snapshot();
    const pendingTimerDelays = pendingTimeouts.map((t) => t.delay);

    // Invariante (issue #91): tras asentarse la interacción no queda trabajo real
    // pendiente (timers/rAF). delay:null en user-event elimina saltos de macrotarea
    // reales por paso; un frame en plena animación es transitorio legítimo, pero no
    // debe sobrevivir al asiento. El sentinel detecta fugas como el timer de 100ms
    // de getClickPosition (Modal.js) si la interceptación desapareciera.
    expect(
      { pendingTimerCount: pendingTimeouts.length, pendingTimerDelays, pendingRafCount },
      'no debe quedar trabajo real (timers/rAF) pendiente tras asentar el Modal',
    ).toEqual({ pendingTimerCount: 0, pendingTimerDelays: [], pendingRafCount: 0 });
  });
});
