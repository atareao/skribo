import { Alert, Button, Grid, Input, InputNumber, Modal, Segmented, Select, Spin, Tabs, theme } from 'antd';
import type { TextAreaRef } from 'antd/es/input/TextArea';
import { useEffect, useMemo, useRef, useState, useDeferredValue } from 'react';
import { useNavigate } from 'react-router-dom';
import { apiGet, apiSend, ApiErrorClass } from '../api/client';
import { listTemplates } from '../api/templates';
import type { TemplateSummary } from '../types/templates';
import MediaPicker from '../components/MediaPicker';
import MarkdownToolbar from '../components/MarkdownToolbar';
import { applyActionToTextarea } from '../utils/markdownFormat';
import PageHeader from '../components/PageHeader';
import FormField from '../components/FormField';
import SeoSection from '../components/post-editor/SeoSection';
import PodcastSection from '../components/post-editor/PodcastSection';
import SoftwareSection from '../components/post-editor/SoftwareSection';
import TemplateSection from '../components/post-editor/TemplateSection';
import {
  EMPTY_DRAFT,
  POST_STATUSES,
  POST_TYPES,
  TEMPLATE_POST_TYPES,
  VISIBILITIES,
  draftFromPost,
  normalizeDraft,
} from '../components/post-editor/postEditorDraft';
import type { PostDraftData } from '../components/post-editor/postEditorDraft';
import usePostEditorState from '../hooks/usePostEditorState';
import {
  clearDraft as clearStoredDraft,
  draftKeyForPost,
  readDraft,
} from '../hooks/useDraftAutosave';
import type {
  MediaFile,
  NewPost,
  PodcastMeta,
  Post,
  PostStatus,
  PostType,
  SoftwareMeta,
  Visibility,
} from '../types/content';
import { buildMediaMarkdown } from '../utils/markdown';

export type { PostDraftData };

export interface PostEditorProps {
  postId?: string;
}

function focusFirstInvalid(id: string): void {
  document.getElementById(id)?.focus();
}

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

export type EditorViewMode = 'edit' | 'preview' | 'split';

function countWords(text: string): number {
  const trimmed = text.trim();
  if (!trimmed) return 0;
  return trimmed.split(/\s+/).length;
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
  const screens = Grid.useBreakpoint();
  // Sin flicker: en el primer render aún no hay matchMedia resuelto.
  const isDesktop = screens.md ?? true;
  const { token } = theme.useToken();

  const [pickerOpen, setPickerOpen] = useState(false);
  const [pickerPurpose, setPickerPurpose] = useState<'insert' | 'featured' | 'og'>('insert');
  const contentRef = useRef<TextAreaRef | null>(null);
  const insertCursorRef = useRef<{ start: number; end: number } | null>(null);

  const [loading, setLoading] = useState(isEdit);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [submitError, setSubmitError] = useState<string | null>(null);
  const [titleError, setTitleError] = useState<string | null>(null);
  const [slugError, setSlugError] = useState<string | null>(null);
  const [podcastAudioUrlError, setPodcastAudioUrlError] = useState<string | null>(null);
  const [softwareVersionError, setSoftwareVersionError] = useState<string | null>(null);
  const [tutorialError, setTutorialError] = useState<string | null>(null);
  const [visibilityError, setVisibilityError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [viewMode, setViewMode] = useState<EditorViewMode>('split');
  const [pendingDraft, setPendingDraft] = useState<PostDraftData | null>(null);
  const [templates, setTemplates] = useState<TemplateSummary[]>([]);
  const [templatesLoading, setTemplatesLoading] = useState(false);
  const [templatesError, setTemplatesError] = useState<string | null>(null);
  const savedRef = useRef(false);

  const draftKey = draftKeyForPost(postId);

  const {
    slug, postType, title, summary, contentMd, postStatus, visibility, tutorialId,
    chapterOrder, featuredMediaId, featuredImageUrl, metaTitle, metaDescription,
    canonicalUrl, ogTitle, ogDescription, ogImageId, ogImageUrl, robotsNoindex,
    focusKeyword, templateName, termInput, podcastAudioUrl, podcastAudioType, podcastDurationSeconds,
    podcastEpisodeNumber, podcastSeasonNumber, podcastEpisodeType, podcastExplicit,
    podcastGuid, softwareVersion, softwareLicense, softwareRepositoryUrl,
    softwareDownloadUrl, softwareChangelogMd, softwareRequirementsMd, softwarePlatform,
    softwareArchitecture,
    setSlug, setPostType, setTitle, setSummary, setContentMd, setPostStatus,
    setVisibility, setTutorialId, setChapterOrder, setFeaturedMediaId,
    setFeaturedImageUrl, setMetaTitle, setMetaDescription, setCanonicalUrl, setOgTitle,
    setOgDescription, setOgImageId, setOgImageUrl, setRobotsNoindex, setFocusKeyword,
    setTemplateName, setTermInput, setPodcastAudioUrl, setPodcastAudioType, setPodcastDurationSeconds,
    setPodcastEpisodeNumber, setPodcastSeasonNumber, setPodcastEpisodeType,
    setPodcastExplicit, setPodcastGuid, setSoftwareVersion, setSoftwareLicense,
    setSoftwareRepositoryUrl, setSoftwareDownloadUrl, setSoftwareChangelogMd,
    setSoftwareRequirementsMd, setSoftwarePlatform, setSoftwareArchitecture,
    applyDraftData, currentDraftData, isDirty, setBaseline, blocker,
  } = usePostEditorState({
    draftKey,
    autosaveEnabled: !loading && !loadError && !saving && !savedRef.current,
    savedRef,
  });

  const deferredContent = useDeferredValue(contentMd);
  const wordCount = useMemo(() => countWords(contentMd), [contentMd]);

  function getContentTextarea(): HTMLTextAreaElement | null {
    const fromRef = contentRef.current?.resizableTextArea?.textArea;
    if (fromRef) return fromRef;
    const native = contentRef.current?.nativeElement;
    if (native instanceof HTMLTextAreaElement) return native;
    const byId = document.getElementById('post-content');
    return byId instanceof HTMLTextAreaElement ? byId : null;
  }

  function captureInsertCursor(): void {
    const ta = getContentTextarea();
    if (ta && typeof ta.selectionStart === 'number') {
      insertCursorRef.current = {
        start: ta.selectionStart,
        end: typeof ta.selectionEnd === 'number' ? ta.selectionEnd : ta.selectionStart,
      };
    }
  }

  function openInsertPicker(): void {
    captureInsertCursor();
    setPickerPurpose('insert');
    setPickerOpen(true);
  }

  function openFeaturedPicker(): void {
    setPickerPurpose('featured');
    setPickerOpen(true);
  }

  function openOgPicker(): void {
    setPickerPurpose('og');
    setPickerOpen(true);
  }

  function closePicker(): void {
    setPickerOpen(false);
  }

  function featuredThumbUrl(media: MediaFile): string {
    if (media.variants.length === 0) return media.url;
    let smallest = media.variants[0]!;
    for (const variant of media.variants) {
      if (variant.width < smallest.width) smallest = variant;
    }
    return smallest.url || media.url;
  }

  function handlePickerSelect(media: MediaFile): void {
    if (pickerPurpose === 'featured') {
      setFeaturedMediaId(media.id);
      setFeaturedImageUrl(featuredThumbUrl(media));
    } else if (pickerPurpose === 'og') {
      setOgImageId(media.id);
      setOgImageUrl(featuredThumbUrl(media));
    } else {
      const alt = media.alt_text && media.alt_text.trim() ? media.alt_text : media.original_name;
      const markdown = buildMediaMarkdown(alt, media.url);
      let start = contentMd.length;
      let end = start;
      const saved = insertCursorRef.current;
      if (
        saved &&
        saved.start >= 0 &&
        saved.start <= contentMd.length &&
        saved.end >= saved.start &&
        saved.end <= contentMd.length
      ) {
        start = saved.start;
        end = saved.end;
      } else {
        const ta = getContentTextarea();
        if (
          ta &&
          typeof ta.selectionStart === 'number' &&
          typeof ta.selectionEnd === 'number' &&
          ta.selectionStart <= contentMd.length &&
          ta.selectionEnd <= contentMd.length
        ) {
          start = ta.selectionStart;
          end = ta.selectionEnd;
        }
      }
      const nextValue = contentMd.slice(0, start) + markdown + contentMd.slice(end);
      setContentMd(nextValue);
      const caret = start + markdown.length;
      const restoreCursor = () => {
        const ta = getContentTextarea();
        if (ta) {
          try {
            ta.focus();
            ta.setSelectionRange(caret, caret);
          } catch {
            // Sin cursor fiable: el contenido ya quedó insertado.
          }
        }
      };
      if (typeof requestAnimationFrame === 'function') {
        requestAnimationFrame(restoreCursor);
      } else {
        setTimeout(restoreCursor, 0);
      }
    }
    setPickerOpen(false);
  }

  useEffect(() => {
    if (!postId) return;
    let cancelled = false;

    async function loadPost() {
      setLoading(true);
      setLoadError(null);
      try {
        const post = await apiGet<Post>(`/api/admin/posts/${postId}`);
        if (cancelled) return;
        const loaded = draftFromPost(post);
        applyDraftData(loaded);
        setBaseline(loaded);
        const storedDraft = readDraft<Partial<PostDraftData>>(draftKeyForPost(postId));
        if (storedDraft) {
          const normalized = normalizeDraft(storedDraft);
          if (JSON.stringify(normalized) !== JSON.stringify(loaded)) {
            setPendingDraft(normalized);
          }
        }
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
  }, [postId, applyDraftData, setBaseline]);

  function parseTermSlugs(input: string): string[] {
    const seen = new Set<string>();
    const result: string[] = [];
    for (const raw of input.split(/[,\n]/)) {
      const slug = raw.trim();
      if (slug && !seen.has(slug)) {
        seen.add(slug);
        result.push(slug);
      }
    }
    return result;
  }

  function handlePostTypeChange(value: string): void {
    const nextType = value as PostType;
    setPostType(nextType);
    // Sin template invisible: fuera de TEMPLATE_POST_TYPES el selector se
    // oculta, así que la selección se limpia para que el payload no la lleve.
    if (!TEMPLATE_POST_TYPES.includes(nextType)) {
      setTemplateName(null);
    }
  }

  function handleTermsKeyDown(event: React.KeyboardEvent<HTMLInputElement>) {
    if (event.key === 'Enter') {
      event.preventDefault();
      setTermInput((prev) => (prev.endsWith(', ') || prev.endsWith(',') || prev === '' ? prev : `${prev}, `));
    }
  }

  useEffect(() => {
    if (postId) return;
    const storedDraft = readDraft<Partial<PostDraftData>>(draftKeyForPost(undefined));
    if (storedDraft) {
      const normalized = normalizeDraft(storedDraft);
      if (JSON.stringify(normalized) !== JSON.stringify(EMPTY_DRAFT)) {
        setPendingDraft(normalized);
      }
    }
  }, [postId]);

  useEffect(() => {
    let cancelled = false;
    async function loadTemplates() {
      setTemplatesLoading(true);
      setTemplatesError(null);
      try {
        // Sin limit el backend aplica su default (20) y el selector
        // quedaría truncado si hubiera más plantillas: pedir un límite
        // amplio explícito para ofrecerlas todas.
        const { items } = await listTemplates({ limit: 200 });
        if (!cancelled) setTemplates(items);
      } catch {
        if (!cancelled) setTemplatesError('No se pudieron cargar las plantillas');
      } finally {
        if (!cancelled) setTemplatesLoading(false);
      }
    }
    void loadTemplates();
    return () => {
      cancelled = true;
    };
  }, []);

  function handleCancel(): void {
    // Con cambios sin guardar, useBlocker intercepta esta navegación y
    // muestra la confirmación Quedarme/Salir; sin cambios, navega directo.
    navigate('/admin/posts');
  }

  function handleContentKeyDown(event: React.KeyboardEvent<HTMLTextAreaElement>): void {
    if (event.nativeEvent.isComposing || event.altKey) return;
    if (!(event.ctrlKey || event.metaKey)) return;
    const key = event.key.toLowerCase();
    const action =
      key === 'b' ? 'bold' : key === 'i' ? 'italic' : key === 'k' ? 'link' : null;
    if (!action) return;
    event.preventDefault();
    applyActionToTextarea(event.currentTarget, contentMd, action, setContentMd);
  }

  async function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSubmitError(null);
    setTitleError(null);
    setSlugError(null);
    setPodcastAudioUrlError(null);
    setSoftwareVersionError(null);
    setTutorialError(null);
    setVisibilityError(null);

    let firstInvalidId: string | null = null;
    if (!title.trim()) {
      setTitleError('El título es obligatorio');
      firstInvalidId ??= 'post-title';
    }
    if (!slug.trim()) {
      setSlugError('El slug es obligatorio');
      firstInvalidId ??= 'post-slug';
    }
    if (postType === 'podcast' && !podcastAudioUrl.trim()) {
      setPodcastAudioUrlError('La URL de audio es obligatoria');
      firstInvalidId ??= 'podcast-audio-url';
    }
    if (postType === 'software' && !softwareVersion.trim()) {
      setSoftwareVersionError('La versión es obligatoria');
      firstInvalidId ??= 'software-version';
    }
    if (visibility === 'password') {
      setVisibilityError(
        'No se puede guardar con contraseña: elige otra visibilidad (pública o privada) hasta que la gestión de contraseña esté disponible.',
      );
      firstInvalidId ??= 'post-visibility';
    }
    if (postType === 'chapter' && !tutorialId.trim()) {
      setTutorialError('El tutorial es obligatorio para un capítulo');
      firstInvalidId ??= 'post-tutorial';
    }
    if (firstInvalidId) {
      focusFirstInvalid(firstInvalidId);
      return;
    }

    const payload: NewPost = {
      slug: slug.trim(),
      post_type: postType,
      title: title.trim(),
      summary: summary.trim() || undefined,
      content_md: contentMd,
      featured_media_id: featuredMediaId,
      meta_title: metaTitle.trim() || undefined,
      meta_description: metaDescription.trim() || undefined,
      canonical_url: canonicalUrl.trim() || undefined,
      og_title: ogTitle.trim() || undefined,
      og_description: ogDescription.trim() || undefined,
      og_image_id: ogImageId,
      // El backend serializa robots_noindex como i64 (0/1)
      robots_noindex: robotsNoindex ? 1 : 0,
      focus_keyword: focusKeyword.trim() || undefined,
      // Guarda del payload: trim (espacios → null) y nunca un template
      // invisible en tipos sin selector de plantilla.
      template_name: TEMPLATE_POST_TYPES.includes(postType)
        ? templateName?.trim() || null
        : null,
      status: postStatus,
      visibility,
      tutorial_id: tutorialId.trim() || undefined,
      chapter_order: chapterOrder ?? 0,
      // TODO(follow-up): hash + preservar-en-ausencia en backend
    };

    payload.term_slugs = parseTermSlugs(termInput);

    if (postType === 'podcast') {
      const podcast: PodcastMeta = {
        audio_url: podcastAudioUrl.trim(),
        audio_type: podcastAudioType.trim() || 'audio/mpeg',
        explicit: podcastExplicit,
      };
      if (podcastDurationSeconds !== undefined && !Number.isNaN(podcastDurationSeconds)) {
        podcast.duration_seconds = podcastDurationSeconds;
      }
      if (podcastEpisodeNumber !== undefined && !Number.isNaN(podcastEpisodeNumber)) {
        podcast.episode_number = podcastEpisodeNumber;
      }
      if (podcastSeasonNumber !== undefined && !Number.isNaN(podcastSeasonNumber)) {
        podcast.season_number = podcastSeasonNumber;
      }
      if (podcastEpisodeType.trim()) podcast.episode_type = podcastEpisodeType.trim();
      if (podcastGuid.trim()) podcast.guid = podcastGuid.trim();
      payload.podcast = podcast;
    }

    if (postType === 'software') {
      const software: SoftwareMeta = { version: softwareVersion.trim() };
      if (softwareLicense.trim()) software.license = softwareLicense.trim();
      if (softwareRepositoryUrl.trim()) software.repository_url = softwareRepositoryUrl.trim();
      if (softwareDownloadUrl.trim()) software.download_url = softwareDownloadUrl.trim();
      if (softwareChangelogMd.trim()) software.changelog_md = softwareChangelogMd;
      if (softwareRequirementsMd.trim()) software.requirements_md = softwareRequirementsMd;
      if (softwarePlatform.trim()) software.platform = softwarePlatform.trim();
      if (softwareArchitecture.trim()) software.architecture = softwareArchitecture.trim();
      payload.software = software;
    }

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
      savedRef.current = true;
      clearStoredDraft(draftKey);
      setBaseline(currentDraftData);
      setPendingDraft(null);
      navigate('/admin/posts');
    } catch (err) {
      const status = errorStatus(err);
      const message = errorMessage(err, 'Error al guardar el post');
      if (status === 409) {
        setSlugError(message);
        focusFirstInvalid('post-slug');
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
    return (
      <div>
        <Alert type="error" title={loadError} showIcon />
        <Button
          type="link"
          onClick={() => navigate('/admin/posts')}
          style={{ marginTop: '0.5rem', paddingLeft: 0 }}
        >
          Volver al listado
        </Button>
      </div>
    );
  }

  const titleField = (
    <FormField
      label="Título"
      htmlFor="post-title"
      extra={
        titleError ? (
          <div id="post-title-error" style={{ color: token.colorError }}>
            {titleError}
          </div>
        ) : undefined
      }
    >
      <Input
        id="post-title"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        status={titleError ? 'error' : undefined}
        aria-invalid={titleError ? true : undefined}
        aria-describedby={titleError ? 'post-title-error' : undefined}
        placeholder="Título del post"
      />
    </FormField>
  );

  const contentEditor = (
    <FormField
      label="Contenido (Markdown)"
      htmlFor="post-content"
      headerRight={
        <div style={{ display: 'flex', alignItems: 'center', gap: token.marginXS, flexWrap: 'wrap' }}>
          <Segmented<EditorViewMode>
            aria-label="Modo de edición"
            value={viewMode}
            onChange={(value) => setViewMode(value)}
            options={[
              { label: 'Editar', value: 'edit' },
              { label: 'Previa', value: 'preview' },
              { label: 'Dividido', value: 'split' },
            ]}
          />
          <Button htmlType="button" onClick={openInsertPicker} disabled={viewMode === 'preview'}>
            Insertar imagen
          </Button>
        </div>
      }
    >
      {viewMode !== 'preview' ? (
        <div>
          <MarkdownToolbar
            textareaRef={contentRef}
            value={contentMd}
            onChange={setContentMd}
            onInsertImage={openInsertPicker}
          />
        </div>
      ) : null}

      {viewMode === 'edit' ? (
        <Input.TextArea
          ref={contentRef}
          id="post-content"
          value={contentMd}
          onChange={(e) => setContentMd(e.target.value)}
          onKeyDown={handleContentKeyDown}
          onSelect={(e) => {
            const target = e.currentTarget;
            insertCursorRef.current = {
              start:
                typeof target.selectionStart === 'number'
                  ? target.selectionStart
                  : target.value.length,
              end:
                typeof target.selectionEnd === 'number'
                  ? target.selectionEnd
                  : target.value.length,
            };
          }}
          rows={18}
          placeholder="# Escribe en Markdown"
        />
      ) : viewMode === 'preview' ? (
        <div
          style={{
            marginTop: token.marginXS,
            border: `1px solid ${token.colorBorderSecondary}`,
            borderRadius: token.borderRadius,
            padding: `${token.paddingSM}px ${token.padding}px`,
            minHeight: '18rem',
            background: token.colorBgContainer,
          }}
        >
          <h3 style={{ marginTop: 0 }}>Vista previa</h3>
          <MarkdownPreview markdown={deferredContent} />
        </div>
      ) : (
        <div style={{ display: 'grid', gridTemplateColumns: isDesktop ? '1fr 1fr' : '1fr', gap: '1rem', alignItems: 'start' }}>
          <div>
            <Input.TextArea
              ref={contentRef}
              id="post-content"
              value={contentMd}
              onChange={(e) => setContentMd(e.target.value)}
              onKeyDown={handleContentKeyDown}
              onSelect={(e) => {
                const target = e.currentTarget;
                insertCursorRef.current = {
                  start:
                    typeof target.selectionStart === 'number'
                      ? target.selectionStart
                      : target.value.length,
                  end:
                    typeof target.selectionEnd === 'number'
                      ? target.selectionEnd
                      : target.value.length,
                };
              }}
              rows={18}
              placeholder="# Escribe en Markdown"
            />
          </div>
          <div
            style={{
              border: `1px solid ${token.colorBorderSecondary}`,
              borderRadius: token.borderRadius,
              padding: `${token.paddingSM}px ${token.padding}px`,
              minHeight: '18rem',
              background: token.colorBgContainer,
            }}
          >
            <h3 style={{ marginTop: 0 }}>Vista previa</h3>
            <MarkdownPreview markdown={deferredContent} />
          </div>
        </div>
      )}
    </FormField>
  );

  // Vista previa OG: imagen propia si hay, si no la destacada (fallback visual).
  const ogPreviewUrl = ogImageUrl ?? featuredImageUrl;

  const settingsPanel = (
    <div>
      <FormField label="Slug" htmlFor="post-slug">
        <Input
          id="post-slug"
          value={slug}
          onChange={(e) => setSlug(e.target.value)}
          status={slugError ? 'error' : undefined}
          aria-invalid={slugError ? true : undefined}
          aria-describedby={slugError ? 'post-slug-error' : undefined}
          placeholder="slug-del-post"
        />
        {slugError ? (
          <div id="post-slug-error" style={{ color: token.colorError }}>
            {slugError}
          </div>
        ) : null}
      </FormField>

      <FormField label="Tipo" htmlFor="post-type">
        <Select
          id="post-type"
          aria-label="Tipo"
          value={postType}
          onChange={handlePostTypeChange}
          options={POST_TYPES.map((value) => ({ value, label: value }))}
          style={{ width: '100%' }}
        />
      </FormField>

      <FormField label="Estado" htmlFor="post-status">
        <Select
          id="post-status"
          aria-label="Estado"
          value={postStatus}
          onChange={(value) => setPostStatus(value as PostStatus)}
          options={POST_STATUSES.map((value) => ({ value, label: value }))}
          style={{ width: '100%' }}
        />
      </FormField>

      <FormField label="Visibilidad" htmlFor="post-visibility">
        <Select
          id="post-visibility"
          aria-label="Visibilidad"
          aria-invalid={visibilityError ? true : undefined}
          aria-describedby={visibilityError ? 'post-visibility-error' : undefined}
          value={visibility}
          onChange={(value) => setVisibility(value as Visibility)}
          options={VISIBILITIES.map((value) => ({ value, label: value }))}
          style={{ width: '100%' }}
        />
        {visibility === 'password' ? (
          <Alert
            type="warning"
            showIcon
            style={{ marginTop: '0.5rem' }}
            title="La gestión de contraseña se habilitará en una fase posterior."
          />
        ) : null}
        {visibilityError ? (
          <div id="post-visibility-error" style={{ color: token.colorError }}>
            {visibilityError}
          </div>
        ) : null}
      </FormField>

      <FormField label="Imagen destacada">
        <div
          style={{
            display: 'flex',
            flexDirection: 'column',
            gap: '0.5rem',
          }}
        >
          {featuredImageUrl ? (
            <>
              <img
                src={featuredImageUrl}
                alt="Imagen destacada seleccionada"
                style={{
                  width: 160,
                  height: 120,
                  objectFit: 'cover',
                  display: 'block',
                  borderRadius: 4,
                }}
              />
              <div style={{ display: 'flex', gap: '0.5rem', flexWrap: 'wrap' }}>
                <Button htmlType="button" onClick={openFeaturedPicker}>
                  Cambiar imagen destacada
                </Button>
                <Button
                  htmlType="button"
                  danger
                  onClick={() => {
                    setFeaturedMediaId(null);
                    setFeaturedImageUrl(null);
                  }}
                >
                  Quitar imagen destacada
                </Button>
              </div>
            </>
          ) : (
            <Button
              htmlType="button"
              onClick={openFeaturedPicker}
              style={{ alignSelf: 'flex-start' }}
            >
              Seleccionar imagen destacada
            </Button>
          )}
        </div>
      </FormField>

      <SeoSection
        metaTitle={metaTitle}
        metaDescription={metaDescription}
        canonicalUrl={canonicalUrl}
        ogTitle={ogTitle}
        ogDescription={ogDescription}
        ogImageId={ogImageId}
        ogPreviewUrl={ogPreviewUrl}
        hasFeaturedImage={Boolean(featuredImageUrl)}
        robotsNoindex={robotsNoindex}
        focusKeyword={focusKeyword}
        onMetaTitleChange={setMetaTitle}
        onMetaDescriptionChange={setMetaDescription}
        onCanonicalUrlChange={setCanonicalUrl}
        onOgTitleChange={setOgTitle}
        onOgDescriptionChange={setOgDescription}
        onOpenOgPicker={openOgPicker}
        onRemoveOgImage={() => {
          setOgImageId(null);
          setOgImageUrl(null);
        }}
        onRobotsNoindexChange={setRobotsNoindex}
        onFocusKeywordChange={setFocusKeyword}
      />

      {TEMPLATE_POST_TYPES.includes(postType) ? (
        <TemplateSection
          templateName={templateName}
          templates={templates}
          loading={templatesLoading}
          loadError={templatesError}
          onTemplateNameChange={setTemplateName}
        />
      ) : null}

      <FormField label="Resumen" htmlFor="post-summary">
        <Input
          id="post-summary"
          value={summary}
          onChange={(e) => setSummary(e.target.value)}
          placeholder="Resumen opcional"
        />
      </FormField>

      <FormField label="Tutorial ID" htmlFor="post-tutorial">
        <Input
          id="post-tutorial"
          value={tutorialId}
          onChange={(e) => setTutorialId(e.target.value)}
          status={tutorialError ? 'error' : undefined}
          aria-invalid={tutorialError ? true : undefined}
          aria-describedby={tutorialError ? 'post-tutorial-error' : undefined}
          placeholder="ID del tutorial (opcional)"
        />
        {tutorialError ? (
          <div id="post-tutorial-error" style={{ color: token.colorError }}>
            {tutorialError}
          </div>
        ) : null}
      </FormField>

      <FormField label="Orden del capítulo" htmlFor="post-chapter-order">
        <InputNumber
          id="post-chapter-order"
          value={chapterOrder}
          onChange={(value) => setChapterOrder(value ?? 0)}
          min={0}
          style={{ width: '100%' }}
        />
      </FormField>

      {/* TODO(follow-up): hash + preservar-en-ausencia en backend */}

      <FormField label="Términos" htmlFor="post-terms">
        <Input
          id="post-terms"
          value={termInput}
          onChange={(e) => setTermInput(e.target.value)}
          onKeyDown={handleTermsKeyDown}
          placeholder="react, rust… (separadas por coma o Enter)"
        />
      </FormField>

      {postType === 'podcast' ? (
        <PodcastSection
          audioUrl={podcastAudioUrl}
          audioType={podcastAudioType}
          durationSeconds={podcastDurationSeconds}
          episodeNumber={podcastEpisodeNumber}
          seasonNumber={podcastSeasonNumber}
          episodeType={podcastEpisodeType}
          explicit={podcastExplicit}
          guid={podcastGuid}
          audioUrlError={podcastAudioUrlError}
          onAudioUrlChange={setPodcastAudioUrl}
          onAudioTypeChange={setPodcastAudioType}
          onDurationSecondsChange={(value) => setPodcastDurationSeconds(value ?? undefined)}
          onEpisodeNumberChange={(value) => setPodcastEpisodeNumber(value ?? undefined)}
          onSeasonNumberChange={(value) => setPodcastSeasonNumber(value ?? undefined)}
          onEpisodeTypeChange={setPodcastEpisodeType}
          onExplicitChange={setPodcastExplicit}
          onGuidChange={setPodcastGuid}
        />
      ) : null}

      {postType === 'software' ? (
        <SoftwareSection
          version={softwareVersion}
          license={softwareLicense}
          repositoryUrl={softwareRepositoryUrl}
          downloadUrl={softwareDownloadUrl}
          changelogMd={softwareChangelogMd}
          requirementsMd={softwareRequirementsMd}
          platform={softwarePlatform}
          architecture={softwareArchitecture}
          versionError={softwareVersionError}
          onVersionChange={setSoftwareVersion}
          onLicenseChange={setSoftwareLicense}
          onRepositoryUrlChange={setSoftwareRepositoryUrl}
          onDownloadUrlChange={setSoftwareDownloadUrl}
          onChangelogMdChange={setSoftwareChangelogMd}
          onRequirementsMdChange={setSoftwareRequirementsMd}
          onPlatformChange={setSoftwarePlatform}
          onArchitectureChange={setSoftwareArchitecture}
        />
      ) : null}
    </div>
  );

  const actionBar = (
    <div
      style={{
        position: 'sticky',
        bottom: 0,
        zIndex: 5,
        display: 'flex',
        justifyContent: 'space-between',
        alignItems: 'center',
        gap: '0.75rem',
        flexWrap: 'wrap',
        padding: '0.75rem 0',
        marginTop: '1rem',
        background: token.colorBgContainer,
        borderTop: `1px solid ${token.colorBorderSecondary}`,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: '0.75rem', flexWrap: 'wrap' }}>
        <span
          role="status"
          aria-live="polite"
          aria-atomic="true"
          style={{ color: isDirty ? token.colorWarning : token.colorTextSecondary }}
        >
          {isDirty ? 'Cambios sin guardar' : 'Sin cambios pendientes'}
        </span>
        <span aria-live="off" style={{ color: token.colorTextSecondary }}>
          {wordCount} {wordCount === 1 ? 'palabra' : 'palabras'}
        </span>
      </div>
      <div style={{ display: 'flex', gap: '0.5rem' }}>
        <Button htmlType="submit" type="primary" loading={saving}>
          Guardar
        </Button>
        <Button htmlType="button" onClick={handleCancel}>
          Cancelar
        </Button>
      </div>
    </div>
  );

  return (
    <div>
      <PageHeader
        title={isEdit ? 'Editar post' : 'Nuevo post'}
        description={isEdit ? 'Actualiza el contenido y los ajustes del post.' : 'Crea una nueva entrada.'}
      />

      {pendingDraft ? (
        <Alert
          type="info"
          showIcon
          style={{ marginBottom: '1rem' }}
          title="Hay un borrador local sin guardar"
          description="Puedes recuperarlo o descartarlo."
          action={
            <div style={{ display: 'flex', gap: '0.5rem', flexWrap: 'wrap' }}>
              <Button
                size="small"
                type="primary"
                onClick={() => {
                  applyDraftData(pendingDraft);
                  setPendingDraft(null);
                }}
              >
                Recuperar borrador
              </Button>
              <Button
                size="small"
                onClick={() => {
                  clearStoredDraft(draftKey);
                  setPendingDraft(null);
                }}
              >
                Descartar borrador
              </Button>
            </div>
          }
        />
      ) : null}

      {submitError ? (
        <Alert type="error" title={submitError} showIcon style={{ marginBottom: '1rem' }} />
      ) : null}

      <form onSubmit={handleSubmit} noValidate>
        {isDesktop ? (
          <div style={{ display: 'grid', gridTemplateColumns: 'minmax(0, 2fr) minmax(18rem, 1fr)', gap: '1.5rem', alignItems: 'start' }}>
            <div style={{ minWidth: 0 }}>
              {titleField}
              {contentEditor}
            </div>
            <aside
              style={{
                border: `1px solid ${token.colorBorderSecondary}`,
                borderRadius: token.borderRadius,
                padding: token.padding,
                background: token.colorBgContainer,
              }}
            >
              <h3 style={{ marginTop: 0 }}>Ajustes</h3>
              {settingsPanel}
            </aside>
          </div>
        ) : (
          <Tabs
            defaultActiveKey="write"
            items={[
              {
                key: 'write',
                label: 'Escribir',
                children: (
                  <div>
                    {titleField}
                    {contentEditor}
                  </div>
                ),
              },
              {
                key: 'settings',
                label: 'Ajustes',
                children: settingsPanel,
              },
            ]}
          />
        )}

        {actionBar}
      </form>

      <Modal
        title="Cambios sin guardar"
        open={blocker.state === 'blocked'}
        okText="Salir sin guardar"
        cancelText="Quedarme"
        onOk={() => blocker.proceed?.()}
        onCancel={() => blocker.reset?.()}
      >
        <p>Tienes cambios sin guardar. Si sales ahora, se perderán.</p>
      </Modal>

      <MediaPicker
        open={pickerOpen}
        title={
          pickerPurpose === 'insert'
            ? 'Insertar imagen'
            : pickerPurpose === 'og'
              ? 'Seleccionar imagen OpenGraph'
              : 'Seleccionar imagen destacada'
        }
        onCancel={closePicker}
        onSelect={handlePickerSelect}
      />
    </div>
  );
}
