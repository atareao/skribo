import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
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
    let id!: ReturnType<typeof setTimeout>;
    const wrapped = () => {
      pendingTimeouts.delete(id);
      if (typeof handler === 'function') {
        (handler as (...a: unknown[]) => void)(...args);
      }
    };
    id = realSetTimeout(wrapped as TimerHandler, delay);
    pendingTimeouts.set(id, { id, delay });
    return id;
  }) as typeof window.setTimeout;

  window.clearTimeout = ((id: ReturnType<typeof setTimeout>) => {
    pendingTimeouts.delete(id);
    return realClearTimeout(id);
  }) as typeof window.clearTimeout;

  window.requestAnimationFrame = ((cb: FrameRequestCallback) => {
    let id!: number;
    const wrapped: FrameRequestCallback = (ts) => {
      pendingRafs.delete(id);
      cb(ts);
    };
    id = realRaf(wrapped);
    pendingRafs.add(id);
    return id;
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
    const user = userEvent.setup();
    const onConfirm = vi.fn();

    render(<PopconfirmHarness onConfirm={onConfirm} />);

    await user.click(screen.getByRole('button', { name: 'Abrir popconfirm' }));
    expect(await screen.findByText('¿Seguro?')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Sí' }));
    await waitFor(() => {
      expect(onConfirm).toHaveBeenCalledTimes(1);
    });

    const { pendingTimeouts, pendingRafCount } = sentinel.snapshot();
    const pendingTimerDelays = pendingTimeouts.map((t) => t.delay);

    // RED (causa raíz): rc-motion / user-event dejan timers o rAF reales
    // pendientes tras completar la interacción. Bajo contención paralela estos
    // timers se estiran y disparan tras el teardown (flakiness / uncaught).
    // El fix GREEN debe eliminar este trabajo real pendiente (p. ej. desactivar
    // animaciones en tests y/o usar delay:null en user-event).
    expect(
      { pendingTimerCount: pendingTimeouts.length, pendingTimerDelays, pendingRafCount },
      'no debe quedar trabajo real (timers/rAF) pendiente tras cerrar el Popconfirm',
    ).toEqual({ pendingTimerCount: 0, pendingTimerDelays: [], pendingRafCount: 0 });
  });

  it('Modal: tras abrir y cerrar con user-event no quedan timers/rAF pendientes', async () => {
    sentinel = installPendingWorkSentinel();
    const user = userEvent.setup();

    render(<ModalHarness />);

    await user.click(screen.getByRole('button', { name: 'Abrir modal' }));
    expect(await screen.findByText('Contenido del modal')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Aceptar' }));

    const { pendingTimeouts, pendingRafCount } = sentinel.snapshot();
    const pendingTimerDelays = pendingTimeouts.map((t) => t.delay);

    expect(
      { pendingTimerCount: pendingTimeouts.length, pendingTimerDelays, pendingRafCount },
      'no debe quedar trabajo real (timers/rAF) pendiente tras cerrar el Modal',
    ).toEqual({ pendingTimerCount: 0, pendingTimerDelays: [], pendingRafCount: 0 });
  });
});
