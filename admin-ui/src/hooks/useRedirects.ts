import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { listRedirects, createRedirect, updateRedirect, deleteRedirect } from '../api/redirects';
import type { ListRedirectsResponse } from '../types/redirects';

export function useRedirects(params: { limit?: number; offset?: number } = {}) {
  return useQuery<ListRedirectsResponse>({
    queryKey: ['redirects', params],
    queryFn: () => listRedirects(params),
  });
}

export function useCreateRedirect() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (payload: { from_path: string; to_path: string; status_code: number }) => createRedirect(payload),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['redirects'] });
    },
  });
}

export function useUpdateRedirect() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, payload }: { id: string; payload: { from_path: string; to_path: string; status_code: number } }) => updateRedirect(id, payload),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['redirects'] });
    },
  });
}

export function useDeleteRedirect() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: string) => deleteRedirect(id),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['redirects'] });
    },
  });
}