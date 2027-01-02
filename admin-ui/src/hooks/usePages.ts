import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { listPages, getPage, createPage, updatePage, deletePage } from '../api/pages';
import type { NewPagePayload, ListPagesResponse, Page } from '../types/content';

export function usePages(params: { limit?: number; offset?: number; status?: string; q?: string } = {}) {
  return useQuery<ListPagesResponse>({
    queryKey: ['pages', params],
    queryFn: () => listPages(params),
  });
}

export function usePage(id: string | undefined) {
  return useQuery<Page>({
    queryKey: ['page', id],
    queryFn: () => getPage(id as string),
    enabled: !!id,
  });
}

export function useCreatePage() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (payload: NewPagePayload) => createPage(payload),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['pages'] });
    },
  });
}

export function useUpdatePage() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, payload }: { id: string; payload: NewPagePayload }) => updatePage(id, payload),
    onSuccess: (_data, variables) => {
      void queryClient.invalidateQueries({ queryKey: ['pages'] });
      void queryClient.invalidateQueries({ queryKey: ['page', variables.id] });
    },
  });
}

export function useDeletePage() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => deletePage(id),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['pages'] });
    },
  });
}