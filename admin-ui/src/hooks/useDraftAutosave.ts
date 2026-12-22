import { useCallback, useEffect, useRef } from 'react';

export interface DraftStorage {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

function defaultStorage(): DraftStorage | null {
  try {
    if (typeof window !== 'undefined' && window.localStorage) {
      return window.localStorage;
    }
  } catch {
    // sin localStorage
  }
  return null;
}

export function draftKeyForPost(postId: string | undefined): string {
  return `skribo-post-draft:${postId ?? 'new'}`;
}

export function readDraft<T>(key: string, storage: DraftStorage | null = defaultStorage()): T | null {
  if (!storage) return null;
  try {
    const raw = storage.getItem(key);
    if (!raw) return null;
    return JSON.parse(raw) as T;
  } catch {
    return null;
  }
}

export function writeDraft<T>(key: string, data: T, storage: DraftStorage | null = defaultStorage()): void {
  if (!storage) return;
  try {
    storage.setItem(key, JSON.stringify(data));
  } catch {
    // cuota o storage no disponible: se ignora
  }
}

export function clearDraft(key: string, storage: DraftStorage | null = defaultStorage()): void {
  if (!storage) return;
  try {
    storage.removeItem(key);
  } catch {
    // ignorar
  }
}

export interface UseDraftAutosaveOptions<T> {
  key: string;
  data: T;
  enabled?: boolean;
  delayMs?: number;
}

export function useDraftAutosave<T>({
  key,
  data,
  enabled = true,
  delayMs = 800,
}: UseDraftAutosaveOptions<T>): { clear: () => void; read: () => T | null } {
  const dataRef = useRef(data);
  useEffect(() => {
    dataRef.current = data;
  }, [data]);

  useEffect(() => {
    if (!enabled) return;
    const timer = setTimeout(() => {
      writeDraft(key, dataRef.current);
    }, delayMs);
    return () => clearTimeout(timer);
  }, [key, data, enabled, delayMs]);

  const clear = useCallback(() => {
    clearDraft(key);
  }, [key]);

  const read = useCallback(() => readDraft<T>(key), [key]);

  return { clear, read };
}

export function useUnsavedChangesWarning(dirty: boolean): void {
  useEffect(() => {
    if (!dirty) return;
    const handler = (event: BeforeUnloadEvent) => {
      event.preventDefault();
      event.returnValue = '';
    };
    window.addEventListener('beforeunload', handler);
    return () => window.removeEventListener('beforeunload', handler);
  }, [dirty]);
}
