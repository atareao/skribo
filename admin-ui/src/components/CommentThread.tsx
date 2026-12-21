import { useMemo, useState } from 'react';
import { Button, Card, Empty, Input, Space, Tag, Typography } from 'antd';
import {
  CheckOutlined,
  DeleteOutlined,
  MessageOutlined,
  StopOutlined,
} from '@ant-design/icons';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import type { Comment, CommentStatus } from '../types/content';

const { Text, Paragraph } = Typography;
const { TextArea } = Input;

export type CommentAction = 'approve' | 'spam' | 'delete' | 'reply';

export interface CommentThreadProps {
  /**
   * Comentarios en forma PLANA. El componente construye el árbol usando
   * `parent_id` (raíz = `parent_id` null/undefined). Se ordenan por fecha
   * de creación ascendente dentro de cada nivel.
   */
  comments: Comment[];
  /** Callback de acción. Para `reply`, `payload.content_md` contiene la respuesta. */
  onAction: (action: CommentAction, id: number, payload?: { content_md: string }) => void;
  /** ID del comentario con acción en curso (deshabilita sus botones). */
  actionLoadingId?: number | null;
}

interface CommentNode extends Comment {
  children: CommentNode[];
}

const STATUS_META: Record<CommentStatus, { color: string; label: string }> = {
  pending: { color: 'gold', label: 'Pendiente' },
  approved: { color: 'green', label: 'Aprobado' },
  spam: { color: 'red', label: 'Spam' },
};

function formatDate(value?: string | null): string {
  if (!value) return '—';
  const d = new Date(value);
  if (Number.isNaN(d.getTime())) return value;
  return d.toLocaleString('es-ES', {
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
  });
}

function byDateAsc(a: Comment, b: Comment): number {
  const da = a.created_at ? new Date(a.created_at).getTime() : 0;
  const db = b.created_at ? new Date(b.created_at).getTime() : 0;
  if (da !== db) return da - db;
  return a.id - b.id;
}

function buildTree(comments: Comment[]): CommentNode[] {
  const byId = new Map<number, CommentNode>();
  for (const c of comments) {
    byId.set(c.id, { ...c, children: [] });
  }

  const roots: CommentNode[] = [];
  for (const c of comments) {
    const node = byId.get(c.id);
    if (!node) continue;
    const parentId = c.parent_id ?? null;
    if (parentId !== null && byId.has(parentId)) {
      byId.get(parentId)?.children.push(node);
    } else {
      roots.push(node);
    }
  }

  const sortNodes = (nodes: CommentNode[]) => {
    nodes.sort(byDateAsc);
    for (const n of nodes) sortNodes(n.children);
  };
  sortNodes(roots);
  return roots;
}

function CommentNodeCard({
  node,
  depth,
  indentStep,
  onAction,
  actionLoadingId,
}: {
  node: CommentNode;
  depth: number;
  indentStep: number;
  onAction: CommentThreadProps['onAction'];
  actionLoadingId?: number | null;
}) {
  const [replyOpen, setReplyOpen] = useState(false);
  const [replyText, setReplyText] = useState('');

  const busy = actionLoadingId === node.id;
  const status = STATUS_META[node.status] ?? { color: 'default', label: node.status };

  const submitReply = () => {
    const content = replyText.trim();
    if (!content) return;
    onAction('reply', node.id, { content_md: content });
    setReplyText('');
    setReplyOpen(false);
  };

  return (
    <div style={{ marginLeft: depth > 0 ? indentStep : 0 }}>
      <Card
        size="small"
        style={{ marginBottom: 12 }}
        styles={{ body: { padding: '12px 16px' } }}
      >
        <Space direction="vertical" size={8} style={{ display: 'flex', width: '100%' }}>
          <Space wrap size="small" style={{ justifyContent: 'space-between', width: '100%' }}>
            <Space wrap size="small">
              <Text strong>{node.author_name}</Text>
              <Tag color={status.color}>{status.label}</Tag>
              <Text type="secondary" style={{ fontSize: 12 }}>
                {formatDate(node.created_at)}
              </Text>
            </Space>
          </Space>

          <Paragraph style={{ marginBottom: 0, whiteSpace: 'pre-wrap', overflowWrap: 'anywhere' }}>
            {node.content_md}
          </Paragraph>

          <Space wrap size="small">
            <Button
              size="small"
              icon={<CheckOutlined />}
              onClick={() => onAction('approve', node.id)}
              disabled={busy || node.status === 'approved'}
            >
              Aprobar
            </Button>
            <Button
              size="small"
              icon={<StopOutlined />}
              onClick={() => onAction('spam', node.id)}
              disabled={busy || node.status === 'spam'}
            >
              Spam
            </Button>
            <Button
              size="small"
              icon={<MessageOutlined />}
              onClick={() => setReplyOpen((v) => !v)}
              disabled={busy}
            >
              Responder
            </Button>
            <Button
              size="small"
              danger
              icon={<DeleteOutlined />}
              onClick={() => onAction('delete', node.id)}
              disabled={busy}
            >
              Borrar
            </Button>
          </Space>

          {replyOpen ? (
            <div style={{ marginTop: 4 }}>
              <TextArea
                aria-label={`Respuesta a ${node.author_name}`}
                placeholder="Escribe una respuesta en Markdown..."
                value={replyText}
                onChange={(e) => setReplyText(e.target.value)}
                autoSize={{ minRows: 3, maxRows: 8 }}
              />
              <Space size="small" style={{ marginTop: 8 }}>
                <Button
                  type="primary"
                  size="small"
                  onClick={submitReply}
                  disabled={busy || replyText.trim() === ''}
                >
                  Enviar respuesta
                </Button>
                <Button
                  size="small"
                  onClick={() => {
                    setReplyOpen(false);
                    setReplyText('');
                  }}
                  disabled={busy}
                >
                  Cancelar
                </Button>
              </Space>
            </div>
          ) : null}
        </Space>
      </Card>

      {node.children.length > 0 ? (
        <div>
          {node.children.map((child) => (
            <CommentNodeCard
              key={child.id}
              node={child}
              depth={depth + 1}
              indentStep={indentStep}
              onAction={onAction}
              actionLoadingId={actionLoadingId}
            />
          ))}
        </div>
      ) : null}
    </div>
  );
}

/**
 * Vista de hilo de comentarios en árbol.
 *
 * Recibe comentarios planos y los anida por `parent_id` (raíz cuando
 * `parent_id` es null/undefined). Cada nodo muestra autor, fecha, estado,
 * contenido y acciones (aprobar / spam / borrar / responder). El
 * formulario de respuesta es plegable por nodo.
 */
export default function CommentThread({
  comments,
  onAction,
  actionLoadingId = null,
}: CommentThreadProps) {
  const roots = useMemo(() => buildTree(comments), [comments]);
  const isMobile = useIsMobile();
  const indentStep = isMobile ? 12 : 24;

  if (comments.length === 0) {
    return <Empty description="No hay comentarios" />;
  }

  return (
    <div aria-label="Hilo de comentarios">
      {roots.map((node) => (
        <CommentNodeCard
          key={node.id}
          node={node}
          depth={0}
          indentStep={indentStep}
          onAction={onAction}
          actionLoadingId={actionLoadingId}
        />
      ))}
    </div>
  );
}
