import { Table, Input, Select, Spin, Pagination, Alert, Button } from 'antd';
import { useNavigate, useSearchParams } from 'react-router-dom';
import { useState, useEffect } from 'react';
import { apiGet } from '../api/client';
import type { Post, PostType, PostStatus } from '../types/content';

const { Option: SelectOption } = Select;

type PostsProps = {
  postType?: PostType;
  status?: PostStatus;
  search?: string;
};

export default function Posts({ postType, status, search }: PostsProps) {
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();

  const [posts, setPosts] = useState<Post[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [pagination, setPagination] = useState<{ limit: number; offset: number }>({ limit: 10, offset: 0 });

  const postTypes: PostType[] = ['post', 'page', 'tutorial', 'chapter', 'podcast', 'software', 'note'];
  const postStatuses: PostStatus[] = ['draft', 'published', 'archived'];

  const currentPostType = postType || (searchParams.get('postType') as PostType | null);
  const currentStatus = status || (searchParams.get('status') as PostStatus | null);
  const currentSearch = search || (searchParams.get('search') || '');

  useEffect(() => {
    let cancelled = false;

    async function fetchPosts() {
      setLoading(true);
      setError(null);

      try {
        const params: Record<string, string> = {};

        if (currentPostType) params.post_type = currentPostType;
        if (currentStatus) params.status = currentStatus;
        if (currentSearch) params.search = currentSearch;
        params.limit = String(pagination.limit);
        params.offset = String(pagination.offset);

        const queryString = new URLSearchParams(params).toString();
        const url = '/api/admin/posts?' + queryString;

        const data = await apiGet<{ items: Post[]; total: number; limit: number; offset: number }>(url);
        setPosts(data.items);

        setPagination({
          limit: data.limit,
          offset: data.offset,
        });
      } catch (err) {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : 'Error al cargar posts');
        }
      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    }

    fetchPosts();

    return () => {
      cancelled = true;
    };
  }, [currentPostType, currentStatus, currentSearch, pagination.limit, pagination.offset]);

  const handlePostTypeChange = (value: PostType) => {
    setPagination({ limit: 10, offset: 0 });
    navigate('/admin/posts?postType=' + value, { replace: true });
  };

  const handleStatusChange = (value: PostStatus) => {
    setPagination({ limit: 10, offset: 0 });
    navigate('/admin/posts?status=' + value, { replace: true });
  };

  const handleSearchInput = (e: React.ChangeEvent<HTMLInputElement>) => {
    const value = (e.target as HTMLInputElement).value;
    setPagination({ limit: 10, offset: 0 });
    navigate('/admin/posts?search=' + encodeURIComponent(value), { replace: true });
  };

  const handlePageChange = (page: number) => {
    setPagination({
      limit: pagination.limit,
      offset: (page - 1) * pagination.limit,
    });
  };

  if (loading) {
    return <Spin size="large" />;
  }

  if (error) {
    return <Alert type="error" title="Error" message={error} />;
  }

  const currentPage = pagination.offset > 0 ? Math.floor(pagination.offset / pagination.limit) + 1 : 1;
  const totalItems = pagination.offset + pagination.limit;

  return (
    <div style={{ padding: '2rem' }}>
      <div style={{ marginBottom: '1.5rem' }}>
        <h2>Posts</h2>

        <div style={{ marginBottom: '1rem' }}>
          <Button type="primary" onClick={() => navigate('/admin/posts/new')}>
            Nuevo
          </Button>
        </div>

        <form>
          <Input.Search
            placeholder="Buscar posts..."
            value={currentSearch}
            onChange={handleSearchInput}
            style={{ width: '300px' }}
          />
        </form>

        <div style={{ marginBottom: '1rem' }}>
          <Select
            style={{ width: 120 }}
            onChange={(value) => handlePostTypeChange(value as PostType)}
            defaultValue={currentPostType}
          >
            <SelectOption value="">Todos</SelectOption>
            {postTypes.map((type) => (
              <SelectOption key={type} value={type}>
                {type}
              </SelectOption>
            ))}
          </Select>

          <Select
            style={{ width: 120, marginLeft: '0.5rem' }}
            onChange={(value) => handleStatusChange(value as PostStatus)}
            defaultValue={currentStatus}
          >
            <SelectOption value="">Todos</SelectOption>
            {postStatuses.map((s) => (
              <SelectOption key={s} value={s}>
                {s}
              </SelectOption>
            ))}
          </Select>
        </div>
      </div>

      <Table
        dataSource={posts}
        columns={[
          {
            title: 'Titulo',
            dataIndex: 'title',
            key: 'title',
          },
          {
            title: 'Tipo',
            dataIndex: 'post_type',
            key: 'post_type',
          },
          {
            title: 'Estado',
            dataIndex: 'status',
            key: 'status',
          },
          {
            title: 'Fecha',
            dataIndex: 'created_at',
            key: 'created_at',
          },
          {
            title: 'Acciones',
            key: 'actions',
            render: (_value: unknown, record: Post) => (
              <Button onClick={() => navigate(`/admin/posts/${record.id}`)}>Editar</Button>
            ),
          },
        ]}
      />

      <Pagination
        current={currentPage}
        pageSize={pagination.limit}
        total={totalItems}
        onChange={handlePageChange}
        showQuickJumper
        showSizeChanger
      />
    </div>
  );
}
