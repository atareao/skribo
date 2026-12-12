import { Alert, Button, Input, InputNumber, Select, Spin } from 'antd';
import { useEffect, useMemo, useState, useDeferredValue } from 'react';
import { useNavigate } from 'react-router-dom';
import { apiGet, apiSend, ApiErrorClass } from '../api/client';
import type { NewPost, Post, PostStatus, PostType, Visibility } from '../types/content';

export interface PostEditorProps {
  postId?: string;
}

const POST_TYPES: PostType[] = ['post', 'page', 'tutorial', 'chapter', 'podcast', 'software', 'note'];
const POST_STATUSES: PostStatus[] = ['draft', 'published', 'archived'];
const VISIBILITIES: Visibility[] = ['public', 'private', 'password'];

function errorStatus(err: unknown): number | undefined {
  return err instanceof ApiErrorClass ? err.status : undefined;
}

function errorMessage(err: unknown, fallback: string): string {
  const raw = err instanceof Error ? err.message : fallback;
  if (!raw) return fallback;
  try {
    const parsed = JSON.parse(raw) as { error?: unknown };
    if (parsed && typeof parsed.error === 'string' && parsed.error) return parsed.error;
  } catch {
    // El mensaje no es JSON: se muestra tal cual.
  }
  return raw;
}

/** Render inline seguro: **negrita** y `código` como nodos React (sin HTML crudo). */
function renderInline(text: string, keyPrefix: string) {
  const parts = text.split(/(\*\*[^*]+\*\*|`[^`]+`)/g).filter(Boolean);
  return parts.map((part, i) => {
    const key = `${keyPrefix}-${i}`;
    if (part.startsWith('**') && part.endsWith('**')) {
      return <strong key={key}>{part.slice(2, -2)}</strong>;
    }
    if (part.startsWith('`') && part.endsWith('`')) {
      return <code key={key}>{part.slice(1, -1)}</code>;
    }
    return <span key={key}>{part}</span>;
  });
}

interface MarkdownPreviewProps {
  markdown: string;
}

/** Previsualización Markdown mínima y segura: todo el texto va como nodo React. */
function MarkdownPreview({ markdown }: MarkdownPreviewProps) {
  const blocks = useMemo(() => {
    const result: React.ReactNode[] = [];
    const lines = markdown.split('\n');
    let listItems: string[] = [];
    let codeLines: string[] | null = null;

    const flushList = () => {
      if (listItems.length > 0) {
        const items = listItems;
        listItems = [];
        result.push(
          <ul key={`list-${result.length}`}>
            {items.map((item, i) => (
              <li key={i}>{renderInline(item, `li-${result.length}-${i}`)}</li>
            ))}
          </ul>,
        );
      }
    };

    const flushCode = () => {
      if (codeLines !== null) {
        result.push(<pre key={`pre-${result.length}`}>{codeLines.join('\n')}</pre>);
        codeLines = null;
      }
    };

    lines.forEach((line) => {
      const key = result.length;
      if (line.startsWith('```')) {
        flushList();
        if (codeLines === null) {
          codeLines = [];
        } else {
          flushCode();
        }
        return;
      }
      if (codeLines !== null) {
        codeLines.push(line);
        return;
      }
      if (line.startsWith('### ')) {
        flushList();
        result.push(<h3 key={key}>{renderInline(line.slice(4), `h3-${key}`)}</h3>);
      } else if (line.startsWith('## ')) {
        flushList();
        result.push(<h2 key={key}>{renderInline(line.slice(3), `h2-${key}`)}</h2>);
      } else if (line.startsWith('# ')) {
        flushList();
        result.push(<h1 key={key}>{renderInline(line.slice(2), `h1-${key}`)}</h1>);
      } else if (line.startsWith('- ') || line.startsWith('* ')) {
        listItems.push(line.slice(2));
      } else if (line.trim() === '') {
        flushList();
      } else {
        flushList();
        result.push(<p key={key}>{renderInline(line, `p-${key}`)}</p>);
      }
    });
    flushList();
    flushCode();
    return result;
  }, [markdown]);

  return <div>{blocks}</div>;
}

export default function PostEditor({ postId }: PostEditorProps) {
  const navigate = useNavigate();
  const isEdit = Boolean(postId);

  const [slug, setSlug] = useState('');
  const [postType, setPostType] = useState<PostType>('post');
  const [title, setTitle] = useState('');
  const [summary, setSummary] = useState('');
  const [contentMd, setContentMd] = useState('');
  const [postStatus, setPostStatus] = useState<PostStatus>('draft');
  const [visibility, setVisibility] = useState<Visibility>('public');
  const [tutorialId, setTutorialId] = useState('');
  const [chapterOrder, setChapterOrder] = useState<number>(0);
  const [passwordHash, setPasswordHash] = useState('');

  const [loading, setLoading] = useState(isEdit);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [submitError, setSubmitError] = useState<string | null>(null);
  const [titleError, setTitleError] = useState<string | null>(null);
  const [slugError, setSlugError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);

  const deferredContent = useDeferredValue(contentMd);

  useEffect(() => {
    if (!postId) return;
    let cancelled = false;

    async function loadPost() {
      setLoading(true);
      setLoadError(null);
      try {
        const post = await apiGet<Post>(`/api/admin/posts/${postId}`);
        if (cancelled) return;
        setSlug(post.slug ?? '');
        setPostType(post.post_type ?? 'post');
        setTitle(post.title ?? '');
        setSummary(post.summary ?? '');
        setContentMd(post.content_md ?? '');
        setPostStatus(post.status ?? 'draft');
        setVisibility(post.visibility ?? 'public');
        setTutorialId(post.tutorial_id ?? '');
        setChapterOrder(post.chapter_order ?? 0);
      } catch (err) {
        if (cancelled) return;
        if (errorStatus(err) === 404) {
          setLoadError('Post no encontrado');
        } else {
          setLoadError(errorMessage(err, 'Error al cargar el post'));
        }
      } finally {
        if (!cancelled) {
          setLoading(false);
        }
      }
    }

    void loadPost();
    return () => {
      cancelled = true;
    };
  }, [postId]);

  async function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSubmitError(null);
    setTitleError(null);
    setSlugError(null);

    if (!title.trim()) {
      setTitleError('El título es obligatorio');
      return;
    }
    if (!slug.trim()) {
      setSlugError('El slug es obligatorio');
      return;
    }

    const payload: NewPost = {
      slug: slug.trim(),
      post_type: postType,
      title: title.trim(),
      summary: summary.trim() || undefined,
      content_md: contentMd,
      status: postStatus,
      visibility,
      tutorial_id: tutorialId.trim() || undefined,
      chapter_order: chapterOrder ?? 0,
      password_hash: passwordHash.trim() || undefined,
    };

    setSaving(true);
    try {
      if (isEdit && postId) {
        await apiSend<Post>(`/api/admin/posts/${postId}`, {
          method: 'PUT',
          body: JSON.stringify(payload),
        });
      } else {
        await apiSend<Post>('/api/admin/posts', {
          method: 'POST',
          body: JSON.stringify(payload),
        });
      }
      navigate('/admin/posts');
    } catch (err) {
      const status = errorStatus(err);
      const message = errorMessage(err, 'Error al guardar el post');
      if (status === 409) {
        setSlugError(message);
      } else if (status === 404) {
        setSubmitError('Post no encontrado');
      } else {
        setSubmitError(message);
      }
    } finally {
      setSaving(false);
    }
  }

  if (loading) {
    return <Spin size="large" />;
  }

  if (loadError) {
    return <Alert type="error" title={loadError} showIcon />;
  }

  return (
    <div style={{ padding: '2rem', maxWidth: '56rem' }}>
      <h2>{isEdit ? 'Editar post' : 'Nuevo post'}</h2>

      {submitError ? (
        <Alert type="error" title={submitError} showIcon style={{ marginBottom: '1rem' }} />
      ) : null}

      <form onSubmit={handleSubmit} noValidate>
        <div style={{ marginBottom: '1rem' }}>
          <label htmlFor="post-title">Título</label>
          <Input
            id="post-title"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            status={titleError ? 'error' : undefined}
            placeholder="Título del post"
          />
          {titleError ? <div style={{ color: '#ff4d4f' }}>{titleError}</div> : null}
        </div>

        <div style={{ marginBottom: '1rem' }}>
          <label htmlFor="post-slug">Slug</label>
          <Input
            id="post-slug"
            value={slug}
            onChange={(e) => setSlug(e.target.value)}
            status={slugError ? 'error' : undefined}
            placeholder="slug-del-post"
          />
          {slugError ? <div style={{ color: '#ff4d4f' }}>{slugError}</div> : null}
        </div>

        <div style={{ marginBottom: '1rem' }}>
          <label htmlFor="post-type">Tipo</label>
          <Select
            id="post-type"
            aria-label="Tipo"
            value={postType}
            onChange={(value) => setPostType(value as PostType)}
            options={POST_TYPES.map((value) => ({ value, label: value }))}
            style={{ width: '100%' }}
          />
        </div>

        <div style={{ marginBottom: '1rem' }}>
          <label htmlFor="post-summary">Resumen</label>
          <Input
            id="post-summary"
            value={summary}
            onChange={(e) => setSummary(e.target.value)}
            placeholder="Resumen opcional"
          />
        </div>

        <div style={{ marginBottom: '1rem' }}>
          <label htmlFor="post-content">Contenido (Markdown)</label>
          <Input.TextArea
            id="post-content"
            value={contentMd}
            onChange={(e) => setContentMd(e.target.value)}
            rows={12}
            placeholder="# Escribe en Markdown"
          />
        </div>

        <div style={{ marginBottom: '1rem' }}>
          <h3>Vista previa</h3>
          <MarkdownPreview markdown={deferredContent} />
        </div>

        <div style={{ marginBottom: '1rem' }}>
          <label htmlFor="post-status">Estado</label>
          <Select
            id="post-status"
            aria-label="Estado"
            value={postStatus}
            onChange={(value) => setPostStatus(value as PostStatus)}
            options={POST_STATUSES.map((value) => ({ value, label: value }))}
            style={{ width: '100%' }}
          />
        </div>

        <div style={{ marginBottom: '1rem' }}>
          <label htmlFor="post-visibility">Visibilidad</label>
          <Select
            id="post-visibility"
            aria-label="Visibilidad"
            value={visibility}
            onChange={(value) => setVisibility(value as Visibility)}
            options={VISIBILITIES.map((value) => ({ value, label: value }))}
            style={{ width: '100%' }}
          />
        </div>

        <div style={{ marginBottom: '1rem' }}>
          <label htmlFor="post-tutorial">Tutorial ID</label>
          <Input
            id="post-tutorial"
            value={tutorialId}
            onChange={(e) => setTutorialId(e.target.value)}
            placeholder="ID del tutorial (opcional)"
          />
        </div>

        <div style={{ marginBottom: '1rem' }}>
          <label htmlFor="post-chapter-order">Orden del capítulo</label>
          <InputNumber
            id="post-chapter-order"
            value={chapterOrder}
            onChange={(value) => setChapterOrder(value ?? 0)}
            min={0}
            style={{ width: '100%' }}
          />
        </div>

        <div style={{ marginBottom: '1rem' }}>
          <label htmlFor="post-password">Contraseña</label>
          <Input.Password
            id="post-password"
            value={passwordHash}
            onChange={(e) => setPasswordHash(e.target.value)}
            placeholder="Dejar en blanco para mantener la actual"
            autoComplete="new-password"
          />
        </div>

        <div style={{ display: 'flex', gap: '0.5rem' }}>
          <Button htmlType="submit" type="primary" loading={saving}>
            Guardar
          </Button>
          <Button htmlType="button" onClick={() => navigate('/admin/posts')}>
            Cancelar
          </Button>
        </div>
      </form>
    </div>
  );
}
