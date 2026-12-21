import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { getSettings, testSettings, updateSettings } from '../api/settings';
import type { SettingsResponse, SettingsTestResult } from '../types/content';

export function useSettings() {
  return useQuery<SettingsResponse>({
    queryKey: ['settings'],
    queryFn: () => getSettings(),
  });
}

export function useUpdateSettings() {
  const queryClient = useQueryClient();
  return useMutation<void, Error, Record<string, string>>({
    mutationFn: (payload: Record<string, string>) => updateSettings(payload),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['settings'] });
    },
  });
}

export interface TestSettingsVariables {
  category: string;
  values: Record<string, string>;
}

/** Prueba de conexión de una integración (`POST /api/admin/settings/test/{cat}`). */
export function useTestSettings() {
  return useMutation<SettingsTestResult, Error, TestSettingsVariables>({
    mutationFn: ({ category, values }) => testSettings(category, values),
  });
}
