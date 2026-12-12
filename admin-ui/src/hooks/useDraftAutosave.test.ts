import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, renderHook } from '@testing-library/react';
import {
  clearDraft,
  draftKeyForPost,
  readDraft,
  useDraftAutosave,
  writeDraft,
} from './useDraftAutosave';

describe('useDraftAutosave helpers', () => {
  afterEach(() => {
    localStorage.clear();
    vi.restoreAllMocks();
  });

  it('usa la clave por post y new para creación', () => {
    expect(draftKeyForPost('123')).toBe('skribo-post-draft:123');
    expect(draftKeyForPost(undefined)).toBe('skribo-post-draft:new');
  });

  it('guarda y recupera un borrador', () => {
    const key = draftKeyForPost('p1');
    writeDraft(key, { title: 'Hola', content: 'Texto' });
    expect(readDraft<{ title: string }>(key)).toEqual({ title: 'Hola', content: 'Texto' });
  });

  it('elimina el borrador al descartar', () => {
    const key = draftKeyForPost('p2');
    writeDraft(key, { title: 'X' });
    clearDraft(key);
    expect(readDraft(key)).toBeNull();
    expect(localStorage.getItem(key)).toBeNull();
  });

  it('tolera localStorage no disponible', () => {
    const throwing: Storage = {
      get length() { return 0; },
      clear() {},
      getItem() { throw new Error('blocked'); },
      key() { return null; },
      removeItem() { throw new Error('blocked'); },
      setItem() { throw new Error('blocked'); },
    };
    expect(() => writeDraft('k', { a: 1 }, throwing)).not.toThrow();
    expect(readDraft('k', throwing)).toBeNull();
    expect(() => clearDraft('k', throwing)).not.toThrow();
    expect(readDraft('k', null)).toBeNull();
    expect(() => writeDraft('k', { a: 1 }, null)).not.toThrow();
    expect(() => clearDraft('k', null)).not.toThrow();
  });

  it('el hook guarda (debounce) y clear elimina', async () => {
    vi.useFakeTimers();
    try {
      const { result, rerender } = renderHook(
        ({ data }: { data: string }) =>
          useDraftAutosave({ key: 'skribo-post-draft:new', data, delayMs: 100 }),
        { initialProps: { data: 'uno' } },
      );

      act(() => {
        vi.advanceTimersByTime(150);
      });
      expect(readDraft<string>('skribo-post-draft:new')).toBe('uno');

      rerender({ data: 'dos' });
      act(() => {
        vi.advanceTimersByTime(150);
      });
      expect(readDraft<string>('skribo-post-draft:new')).toBe('dos');

      act(() => {
        result.current.clear();
      });
      expect(readDraft('skribo-post-draft:new')).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });
});
