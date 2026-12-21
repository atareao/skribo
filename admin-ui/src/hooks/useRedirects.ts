import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import {
  listRedirects,
  getRedirect,
  createRedirect,
  updateRedirect,
  deleteRedirect,
} from '../api/redirects';
import type { ListRedirectsResponse, NewRedirect, Redirect } from '../types/redirects';

export function useRedirects(params: { limit?: number; offset?: number } = {}) {
  return useQuery<ListRedirectsResponse>({
    queryKey: ['redirects', params],
    queryFn: () => listRedirects(params),
  });
}

export function useRedirect(id: string | undefined) {
  return useQuery<Redirect>({
    queryKey: ['redirect', id],
    queryFn: () => getRedirect(id as string),
    enabled: !!id,
  });
}

export function useCreateRedirect() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (payload: NewRedirect) => createRedirect(payload),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['redirects'] });
    },
  });
}

export function useUpdateRedirect() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, payload }: { id: string; payload: NewRedirect }) => updateRedirect(id, payload),
    onSuccess: (_data, variables) => {
      void queryClient.invalidateQueries({ queryKey: ['redirects'] });
      void queryClient.invalidateQueries({ queryKey: ['redirect', variables.id] });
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
