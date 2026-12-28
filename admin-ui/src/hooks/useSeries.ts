import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { listSeries, getSeriesBySlug, createSeries, updateSeries, deleteSeries, reorderSeries } from '../api/series';
import type { NewSeriesPayload, ListSeriesResponse, Series } from '../types/content';

export function useSeries(params: { limit?: number; offset?: number; type?: string; status?: string; q?: string } = {}) {
  return useQuery<ListSeriesResponse>({
    queryKey: ['series', params],
    queryFn: () => listSeries(params),
  });
}

export function useSeriesDetail(slug: string | undefined) {
  return useQuery<Series>({
    queryKey: ['series', 'by-slug', slug],
    queryFn: () => getSeriesBySlug(slug as string),
    enabled: !!slug,
  });
}

export function useCreateSeries() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (payload: NewSeriesPayload) => createSeries(payload),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['series'] });
    },
  });
}

export function useUpdateSeries() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, payload }: { id: string; payload: NewSeriesPayload }) => updateSeries(id, payload),
    onSuccess: (_data, variables) => {
      void queryClient.invalidateQueries({ queryKey: ['series'] });
      void queryClient.invalidateQueries({ queryKey: ['series', variables.id] });
    },
  });
}

export function useArchiveSeries() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => deleteSeries(id),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['series'] });
    },
  });
}

export function useReorderSeries() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (payload: { series_orders: { id: number; sort_order: number }[] }) => reorderSeries(payload),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['series'] });
    },
  });
}