import { Table, Input, Select, Pagination, Alert, Button, Empty, Flex, Popconfirm, Space, theme, message } from 'antd';
import type { ColumnsType } from 'antd/es/table';
import { useNavigate, useSearchParams } from 'react-router-dom';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import PageHeader from '../components/PageHeader.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { apiGet, deletePost } from '../api/client';
import type { ListPostsResponse, Post, PostStatus, PostType } from '../types/content';

const POST_TYPES: PostType[] = ['post', 'page', 'tutorial', 'chapter', 'podcast', 'software', 'note'];
const POST_STATUSES: PostStatus[] = ['draft', 'published', 'archived'];
const POST_TYPE_OPTIONS = [
  { value: '', label: 'Todos' },
  ...POST_TYPES.map((t) => ({ value: t, label: t })),
];
const POST_STATUS_OPTIONS = [
  { value: '', label: 'Todos' },
  ...POST_STATUSES.map((s) => ({ value: s, label: s })),
];

function isPostType(v: string | null): v is PostType {
  return v !== null && (POST_TYPES as readonly string[]).includes(v);
}
function isPostStatus(v: string | null): v is PostStatus {
  return v !== null && (POST_STATUSES as readonly string[]).includes(v);
}
const PUBLIC_PREFIX = {
  post: '/post',
  page: '/page',
  tutorial: '/tutorial',
  podcast: '/podcast',
  software: '/software',
  note: '/note',
} as const;

/** URL pública de un post según su tipo; los capítulos no tienen URL propia en el listado. */
function publicPostUrl(post: Pick<Post, 'post_type' | 'slug'>): string | null {
  if (post.post_type === 'chapter' || !post.slug) return null;
  const path = `${PUBLIC_PREFIX[post.post_type]}/${post.slug}/`;
  // En dev Vite sirve /admin/ en 5173 y el path relativo caería en Vite (404/base);
  // apuntar al backend. En prod mismo origen, relativo.
  return import.meta.env.DEV ? `http://127.0.0.1:8080${path}` : path;
}

function errorMessage(err: unknown, fallback: string): string {
  const raw = err instanceof Error ? err.message : fallback;
  if (!raw) return fallback;
  try {
    const parsed = JSON.parse(raw) as { error?: unknown };
    if (parsed && typeof parsed.error === 'string' && parsed.error) return parsed.error;
  } catch {
    // no JSON
  }
  return raw;
}

export interface PostsProps {
  postType?: PostType;
  status?: PostStatus;
  search?: string;
}

export default function Posts(props: PostsProps) {
  const { token } = theme.useToken();
  const navigate = useNavigate();
  const isMobile = useIsMobile();
  const [searchParams, setSearchParams] = useSearchParams();

  const propPostType = props.postType;
  const propStatus = props.status;
  const propSearch = props.search;

  const urlPostTypeRaw = propPostType === undefined ? searchParams.get('post_type') ?? searchParams.get('postType') : null;
  const urlStatusRaw = propStatus === undefined ? searchParams.get('status') : null;
  const urlQRaw = propSearch === undefined ? searchParams.get('q') ?? searchParams.get('search') : null;

  const currentPostType: PostType | '' = propPostType ?? (isPostType(urlPostTypeRaw) ? urlPostTypeRaw : '');
  const currentStatus: PostStatus | '' = propStatus ?? (isPostStatus(urlStatusRaw) ? urlStatusRaw : '');
  const currentQ = propSearch ?? (urlQRaw ?? '');

  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const [posts, setPosts] = useState<Post[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [pagination, setPagination] = useState({ limit: 10, offset: 0 });
  const [total, setTotal] = useState(0);
  const [reloadKey, setReloadKey] = useState(0);
  const [deletingId, setDeletingId] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    const controller = new AbortController();

    async function fetchPosts() {
      setLoading(true);
      setError(null);
      const params = new URLSearchParams();
      if (currentPostType) params.set('post_type', currentPostType);
      if (currentStatus) params.set('status', currentStatus);
      params.set('limit', String(pagination.limit));
      params.set('offset', String(pagination.offset));

      let url: string;
      if (currentQ) {
        params.set('q', currentQ);
        url = `/api/admin/search?${params.toString()}`;
      } else {
        url = `/api/admin/posts?${params.toString()}`;
      }

      try {
        const data = await apiGet<ListPostsResponse>(url, { signal: controller.signal });
        if (cancelled) return;
        const items = data.items ?? [];
        setPosts(items);
        setTotal(data.total ?? items.length);
        setPagination({
          limit: data.limit ?? pagination.limit,
          offset: data.offset ?? pagination.offset,
        });
      } catch (err) {
        if (cancelled) return;
        if (err instanceof DOMException && err.name === 'AbortError') return;
        setError(errorMessage(err, 'Error al cargar posts'));
      } finally {
        if (!cancelled) setLoading(false);
      }
    }

    void fetchPosts();
    return () => {
      cancelled = true;
      controller.abort();
    };
  }, [currentPostType, currentStatus, currentQ, pagination.limit, pagination.offset, reloadKey]);

  useEffect(() => () => {
    if (debounceRef.current) clearTimeout(debounceRef.current);
  }, []);

  const updateParams = useCallback((updates: Record<string, string | null>, resetPage = true) => {
    const next = new URLSearchParams(searchParams);
    for (const [k, v] of Object.entries(updates)) {
      if (v === null || v === '') next.delete(k);
      else next.set(k, v);
    }
    setSearchParams(next, { replace: true });
    if (resetPage) setPagination((p) => ({ limit: p.limit, offset: 0 }));
  }, [searchParams, setSearchParams]);

  const handlePostTypeChange = (value: PostType | '') => {
    updateParams({ post_type: value || null, postType: null });
  };
  const handleStatusChange = (value: PostStatus | '') => {
    updateParams({ status: value || null });
  };
  const handleSearchChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = e.target.value;
    if (debounceRef.current) clearTimeout(debounceRef.current);
    debounceRef.current = setTimeout(() => {
      const next = new URLSearchParams(searchParams);
      if (value) { next.set('q', value); next.delete('search'); }
      else { next.delete('q'); next.delete('search'); }
      setSearchParams(next, { replace: true });
      setPagination((p) => ({ limit: p.limit, offset: 0 }));
    }, 300);
  };

  const handlePageChange = (page: number, pageSize?: number) => {
    const size = pageSize ?? pagination.limit;
    setPagination({ limit: size, offset: (page - 1) * size });
  };

  const currentPage = pagination.limit > 0 ? Math.floor(pagination.offset / pagination.limit) + 1 : 1;

  const handleDelete = useCallback(
    async (post: Post) => {
      setDeletingId(post.id);
      try {
        await deletePost(post.id);
        void message.success('Post borrado');
        // Patrón Media: si era el último elemento de una página >1, retroceder
        // de página ya recarga la lista; en el resto, bump de reloadKey.
        if (posts.length === 1 && pagination.offset > 0) {
          setPagination((prev) => ({
            limit: prev.limit,
            offset: Math.max(0, prev.offset - prev.limit),
          }));
        } else {
          setReloadKey((k) => k + 1);
        }
      } catch (err) {
        void message.error(errorMessage(err, 'Error al borrar el post'));
      } finally {
        setDeletingId(null);
      }
    },
    [posts.length, pagination.offset],
  );

  const columns: ColumnsType<Post> = useMemo(() => [
    { title: 'Título', dataIndex: 'title', key: 'title' },
    { title: 'Tipo', dataIndex: 'post_type', key: 'post_type' },
    { title: 'Estado', dataIndex: 'status', key: 'status' },
    { title: 'Fecha', dataIndex: 'created_at', key: 'created_at' },
    {
      title: 'Acciones',
      key: 'actions',
      render: (_v: unknown, record: Post) => {
        const url = publicPostUrl(record);
        return (
          <Space size="small">
            <Button aria-label={`Editar ${record.title}`} onClick={() => navigate(`/admin/posts/${record.id}`)}>Editar</Button>
            {record.status === "published" && record.visibility === "public" && record.slug && url !== null ? (
              <Button
                href={url}
                target="_blank"
                rel="noopener noreferrer"
                aria-label={`Mostrar ${record.title}`}
              >
                Mostrar
              </Button>
            ) : null}
            <Popconfirm
              title="¿Borrar este post?"
              description="Esta acción no se puede deshacer."
              okText="Borrar"
              cancelText="Cancelar"
              okButtonProps={{ danger: true }}
              onConfirm={() => handleDelete(record)}
            >
              <Button danger aria-label={`Borrar ${record.title}`} loading={deletingId === record.id}>
                Borrar
              </Button>
            </Popconfirm>
          </Space>
        );
      },
    },
  ], [navigate, handleDelete, deletingId]);

  return (
    <div>
      <div data-testid="posts-header" style={{ marginBottom: token.marginLG }}>
        <PageHeader
          title="Posts"
          extra={
            <Button type="primary" onClick={() => navigate('/admin/posts/new')}>
              Nuevo
            </Button>
          }
        />
        <form onSubmit={(e) => e.preventDefault()}>
          <Input.Search
            placeholder="Buscar posts..."
            defaultValue={currentQ}
            onChange={handleSearchChange}
            style={{ width: isMobile ? '100%' : 300 }}
          />
        </form>
        <Flex
          data-testid="posts-filters"
          gap={token.marginXS}
          wrap="wrap"
          style={{ marginTop: token.marginXS, marginBottom: token.margin }}
        >
          <Select
            aria-label="Filtrar por tipo"
            style={{ width: isMobile ? '100%' : 120 }}
            value={currentPostType || ''}
            options={POST_TYPE_OPTIONS}
            onChange={(v: string) => handlePostTypeChange(v as PostType | '')}
          />
          <Select
            aria-label="Filtrar por estado"
            style={{ width: isMobile ? '100%' : 120 }}
            value={currentStatus || ''}
            options={POST_STATUS_OPTIONS}
            onChange={(v: string) => handleStatusChange(v as PostStatus | '')}
          />
        </Flex>
      </div>

      {error && <Alert type="error" title={error} showIcon style={{ marginBottom: token.margin }} />}

      <div style={{ width: '100%', overflowX: isMobile ? 'auto' : undefined }}>
        <Table<Post>
          rowKey="id"
          loading={loading}
          dataSource={posts}
          columns={columns}
          pagination={false}
          scroll={{ x: 'max-content' }}
          locale={{
            emptyText: loading ? null : (
              <Empty description="No hay posts que mostrar" />
            ),
          }}
        />
      </div>

      <Pagination
        current={currentPage}
        pageSize={pagination.limit}
        total={total}
        onChange={handlePageChange}
        showQuickJumper={!isMobile}
        showSizeChanger={!isMobile}
        size={isMobile ? 'small' : undefined}
        style={{ marginTop: token.marginLG }}
      />
    </div>
  );
}
