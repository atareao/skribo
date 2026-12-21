import { useCallback, useMemo, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { Alert, Empty, Modal, Radio, Skeleton, Space, Typography, message } from 'antd';
import PageHeader from '../components/PageHeader.tsx';
import CommentThread from '../components/CommentThread.tsx';
import type { CommentAction } from '../components/CommentThread.tsx';
import {
  useApproveComment,
  useComments,
  useDeleteComment,
  useReplyComment,
  useSpamComment,
} from '../hooks/useComments';
import type { CommentStatus } from '../types/content';

const { Text } = Typography;

type StatusFilter = '' | CommentStatus;

const FILTER_OPTIONS: { value: StatusFilter; label: string }[] = [
  { value: '', label: 'Todos' },
  { value: 'pending', label: 'Pendientes' },
  { value: 'approved', label: 'Aprobados' },
  { value: 'spam', label: 'Spam' },
];

function parseStatusFilter(raw: string | null): StatusFilter {
  return raw === 'pending' || raw === 'approved' || raw === 'spam' ? raw : '';
}

export function CommentsDashboard() {
  const [searchParams, setSearchParams] = useSearchParams();
  const statusFilter = parseStatusFilter(searchParams.get('status'));

  const { data, isLoading, error } = useComments({
    page: 1,
    per_page: 50,
    status: statusFilter || undefined,
  });
  const comments = useMemo(() => data?.items ?? [], [data]);

  const approveComment = useApproveComment();
  const spamComment = useSpamComment();
  const replyComment = useReplyComment();
  const deleteComment = useDeleteComment();

  const [actionLoadingId, setActionLoadingId] = useState<number | null>(null);
  const [pendingDeleteId, setPendingDeleteId] = useState<number | null>(null);

  const handleStatusChange = useCallback(
    (value: StatusFilter) => {
      if (value === '') {
        setSearchParams({}, { replace: true });
      } else {
        setSearchParams({ status: value }, { replace: true });
      }
    },
    [setSearchParams],
  );

  const performAction = useCallback(
    async (action: CommentAction, commentId: number, payload?: { content_md: string }) => {
      setActionLoadingId(commentId);
      try {
        if (action === 'approve') {
          await approveComment.mutateAsync(commentId);
          message.success('Comentario aprobado');
        } else if (action === 'spam') {
          await spamComment.mutateAsync(commentId);
          message.success('Comentario marcado como spam');
        } else if (action === 'reply') {
          await replyComment.mutateAsync({
            id: commentId,
            payload: { content_md: payload?.content_md ?? '' },
          });
          message.success('Respuesta enviada');
        } else if (action === 'delete') {
          await deleteComment.mutateAsync(commentId);
          message.success('Comentario borrado');
        }
      } catch (err) {
        message.error(err instanceof Error ? err.message : 'Error al ejecutar la acción');
      } finally {
        setActionLoadingId(null);
      }
    },
    [approveComment, spamComment, replyComment, deleteComment],
  );

  const handleAction = useCallback(
    (action: CommentAction, commentId: number, payload?: { content_md: string }) => {
      if (action === 'delete') {
        setPendingDeleteId(commentId);
        return;
      }
      void performAction(action, commentId, payload);
    },
    [performAction],
  );

  const pendingDelete = comments.find((c) => c.id === pendingDeleteId) ?? null;

  const confirmDelete = useCallback(() => {
    const id = pendingDeleteId;
    if (id === null) return;
    setPendingDeleteId(null);
    void performAction('delete', id);
  }, [pendingDeleteId, performAction]);

  const showList = !isLoading && !error && comments.length > 0;
  const showEmpty = !isLoading && !error && comments.length === 0;

  return (
    <div>
      <PageHeader
        title="Comentarios"
        description="Modera, aprueba y responde los comentarios del sitio."
      />

      <Space direction="vertical" size="middle" style={{ display: 'flex', width: '100%' }}>
        <div
          role="group"
          aria-label="Filtrar por estado"
          style={{ maxWidth: '100%', overflowX: 'auto' }}
        >
          <Space wrap size="small" align="center">
            <Text strong>Estado</Text>
            <Radio.Group
              optionType="button"
              buttonStyle="solid"
              value={statusFilter}
              options={FILTER_OPTIONS}
              onChange={(e) =>
                handleStatusChange(
                  parseStatusFilter(typeof e.target.value === 'string' ? e.target.value : null),
                )
              }
            />
          </Space>
        </div>

        {error ? (
          <Alert
            type="error"
            showIcon
            message="Error al cargar comentarios"
            description={error instanceof Error ? error.message : String(error)}
          />
        ) : null}

        {isLoading ? (
          <div aria-busy="true" aria-label="Cargando comentarios">
            <Skeleton active paragraph={{ rows: 4 }} />
          </div>
        ) : null}

        {showEmpty ? (
          <Empty
            description={
              statusFilter ? 'No hay comentarios con este estado' : 'No hay comentarios'
            }
          />
        ) : null}

        {showList ? (
          <CommentThread
            comments={comments}
            onAction={handleAction}
            actionLoadingId={actionLoadingId}
          />
        ) : null}
      </Space>

      <Modal
        open={pendingDeleteId !== null}
        title="¿Borrar este comentario?"
        okText="Borrar"
        cancelText="Cancelar"
        okButtonProps={{ danger: true }}
        onOk={confirmDelete}
        onCancel={() => setPendingDeleteId(null)}
      >
        <Text>
          Se eliminará el comentario
          {pendingDelete ? ` de ${pendingDelete.author_name}` : ''} y sus respuestas. Esta acción
          no se puede deshacer.
        </Text>
      </Modal>
    </div>
  );
}

export default CommentsDashboard;
