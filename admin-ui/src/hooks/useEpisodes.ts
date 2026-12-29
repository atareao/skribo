import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { listEpisodesBySeries, getEpisode, getEpisodeBySlugs, createEpisode, publishEpisode, reorderEpisodes, updateEpisode, deleteEpisode } from '../api/episodes';
import type { ListEpisodesParams } from '../api/episodes';
import type { NewEpisodePayload, ListEpisodesResponse, Episode, EpisodeWithNeighbors } from '../types/content';

export function useEpisodes(seriesId: number | undefined, params: ListEpisodesParams = {}) {
  return useQuery<ListEpisodesResponse>({
    queryKey: ['episodes', seriesId, params],
    queryFn: () => listEpisodesBySeries(seriesId as number, params),
    enabled: !!seriesId,
  });
}

export function useEpisode(id: number | undefined) {
  return useQuery<Episode>({
    queryKey: ['episode', id],
    queryFn: () => getEpisode(id as number),
    enabled: !!id,
  });
}

export function useEpisodeDetail(seriesSlug: string | undefined, episodeSlug: string | undefined) {
  return useQuery<EpisodeWithNeighbors>({
    queryKey: ['episode', 'by-slug', seriesSlug, episodeSlug],
    queryFn: () => getEpisodeBySlugs(seriesSlug as string, episodeSlug as string),
    enabled: !!seriesSlug && !!episodeSlug,
  });
}

export function useCreateEpisode(seriesId: number) {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (payload: NewEpisodePayload) => createEpisode(seriesId, payload),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['episodes', seriesId] });
      void queryClient.invalidateQueries({ queryKey: ['series'] });
    },
  });
}

export function usePublishEpisode() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: number) => publishEpisode(id),
    onSuccess: (_data, id) => {
      void queryClient.invalidateQueries({ queryKey: ['episode', id] });
      void queryClient.invalidateQueries({ queryKey: ['episodes'] });
    },
  });
}

export function useReorderEpisodes() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (payload: { episode_orders: { id: number; sort_order: number }[] }) => reorderEpisodes(payload),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['episodes'] });
    },
  });
}

export function useUpdateEpisode() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, payload }: { id: number, payload: NewEpisodePayload }) => updateEpisode(id, payload),
    onSuccess: (_data, { id }) => {
      void queryClient.invalidateQueries({ queryKey: ['episode', id] });
      void queryClient.invalidateQueries({ queryKey: ['episodes'] });
      void queryClient.invalidateQueries({ queryKey: ['series'] });
    },
  });
}

export function useDeleteEpisode() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: number) => deleteEpisode(id),
    onSuccess: (_data, id) => {
      void queryClient.invalidateQueries({ queryKey: ['episode', id] });
      void queryClient.invalidateQueries({ queryKey: ['episodes'] });
      void queryClient.invalidateQueries({ queryKey: ['series'] });
    },
  });
}
