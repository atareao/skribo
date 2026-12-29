import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { listComments, approveComment, spamComment, replyComment, deleteComment } from '../api/comments';
import type { ListCommentsParams } from '../api/comments';
import type { ListCommentsResponse } from '../types/content';

export function useComments(params: ListCommentsParams = {}, enabled = true) {
  return useQuery<ListCommentsResponse>({
    queryKey: ['comments', params],
    queryFn: () => listComments(params),
    enabled,
  });
}

export function useApproveComment() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: number) => approveComment(id),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['comments'] });
    },
  });
}

export function useSpamComment() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: number) => spamComment(id),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['comments'] });
    },
  });
}

export function useReplyComment() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: ({ id, payload }: { id: number; payload: { content_md: string; author_name?: string | null } }) => replyComment(id, payload),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['comments'] });
    },
  });
}

export function useDeleteComment() {
  const queryClient = useQueryClient();
  return useMutation({
    mutationFn: (id: number) => deleteComment(id),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['comments'] });
    },
  });
}