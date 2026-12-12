import { Alert, Button, Grid, Input, InputNumber, Segmented, Select, Spin, Switch, Tabs, theme } from 'antd';
import type { TextAreaRef } from 'antd/es/input/TextArea';
import { useEffect, useMemo, useRef, useState, useDeferredValue } from 'react';
import { useNavigate } from 'react-router-dom';
import { apiGet, apiSend, ApiErrorClass } from '../api/client';
import MediaPicker from '../components/MediaPicker';
import MarkdownToolbar from '../components/MarkdownToolbar';
import { applyActionToTextarea } from '../utils/markdownFormat';
import PageHeader from '../components/PageHeader';
import {
  clearDraft as clearStoredDraft,
  draftKeyForPost,
  readDraft,
  useDraftAutosave,
  useUnsavedChangesWarning,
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

export interface PostEditorProps {
  postId?: string;
}

const POST_TYPES: PostType[] = ['post', 'page', 'tutorial', 'chapter', 'podcast', 'software', 'note'];
const POST_STATUSES: PostStatus[] = ['draft', 'published', 'archived'];
const VISIBILITIES: Visibility[] = ['public', 'private', 'password'];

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

export interface PostDraftData {
  slug: string;
  postType: PostType;
  title: string;
  summary: string;
  contentMd: string;
  postStatus: PostStatus;
  visibility: Visibility;
  tutorialId: string;
  chapterOrder: number;
  featuredMediaId: string | null;
  featuredImageUrl: string | null;
  termInput: string;
  podcastAudioUrl: string;
  podcastAudioType: string;
  podcastDurationSeconds: number | undefined;
  podcastEpisodeNumber: number | undefined;
  podcastSeasonNumber: number | undefined;
  podcastEpisodeType: string;
  podcastExplicit: boolean;
  podcastGuid: string;
  softwareVersion: string;
  softwareLicense: string;
  softwareRepositoryUrl: string;
  softwareDownloadUrl: string;
  softwareChangelogMd: string;
  softwareRequirementsMd: string;
  softwarePlatform: string;
  softwareArchitecture: string;
}

const EMPTY_DRAFT: PostDraftData = {
  slug: '',
  postType: 'post',
  title: '',
  summary: '',
  contentMd: '',
  postStatus: 'draft',
  visibility: 'public',
  tutorialId: '',
  chapterOrder: 0,
  featuredMediaId: null,
  featuredImageUrl: null,
  termInput: '',
  podcastAudioUrl: '',
  podcastAudioType: 'audio/mpeg',
  podcastDurationSeconds: undefined,
  podcastEpisodeNumber: undefined,
  podcastSeasonNumber: undefined,
  podcastEpisodeType: '',
  podcastExplicit: false,
  podcastGuid: '',
  softwareVersion: '',
  softwareLicense: '',
  softwareRepositoryUrl: '',
  softwareDownloadUrl: '',
  softwareChangelogMd: '',
  softwareRequirementsMd: '',
  softwarePlatform: '',
  softwareArchitecture: '',
};

function normalizeDraft(partial: Partial<PostDraftData>): PostDraftData {
  const merged = { ...EMPTY_DRAFT, ...partial };
  const asString = (v: unknown, fallback: string): string => (typeof v === 'string' ? v : fallback);
  const asOptionalNumber = (v: unknown): number | undefined =>
    typeof v === 'number' && Number.isFinite(v) ? v : undefined;
  const postType = POST_TYPES.includes(merged.postType as PostType)
    ? (merged.postType as PostType)
    : EMPTY_DRAFT.postType;
  const postStatus = POST_STATUSES.includes(merged.postStatus as PostStatus)
    ? (merged.postStatus as PostStatus)
    : EMPTY_DRAFT.postStatus;
  const visibility = VISIBILITIES.includes(merged.visibility as Visibility)
    ? (merged.visibility as Visibility)
    : EMPTY_DRAFT.visibility;

  return {
    ...merged,
    slug: asString(merged.slug, EMPTY_DRAFT.slug),
    postType,
    title: asString(merged.title, EMPTY_DRAFT.title),
    summary: asString(merged.summary, EMPTY_DRAFT.summary),
    contentMd: asString(merged.contentMd, EMPTY_DRAFT.contentMd),
    postStatus,
    visibility,
    tutorialId: asString(merged.tutorialId, EMPTY_DRAFT.tutorialId),
    chapterOrder:
      typeof merged.chapterOrder === 'number' && Number.isFinite(merged.chapterOrder)
        ? merged.chapterOrder
        : EMPTY_DRAFT.chapterOrder,
    featuredMediaId:
      typeof merged.featuredMediaId === 'string' || merged.featuredMediaId === null
        ? merged.featuredMediaId
        : EMPTY_DRAFT.featuredMediaId,
    featuredImageUrl:
      typeof merged.featuredImageUrl === 'string' || merged.featuredImageUrl === null
        ? merged.featuredImageUrl
        : EMPTY_DRAFT.featuredImageUrl,
    termInput: asString(merged.termInput, EMPTY_DRAFT.termInput),
    podcastAudioUrl: asString(merged.podcastAudioUrl, EMPTY_DRAFT.podcastAudioUrl),
    podcastAudioType: asString(merged.podcastAudioType, EMPTY_DRAFT.podcastAudioType),
    podcastDurationSeconds: asOptionalNumber(merged.podcastDurationSeconds),
    podcastEpisodeNumber: asOptionalNumber(merged.podcastEpisodeNumber),
    podcastSeasonNumber: asOptionalNumber(merged.podcastSeasonNumber),
    podcastEpisodeType: asString(merged.podcastEpisodeType, EMPTY_DRAFT.podcastEpisodeType),
    podcastExplicit:
      typeof merged.podcastExplicit === 'boolean'
        ? merged.podcastExplicit
        : EMPTY_DRAFT.podcastExplicit,
    podcastGuid: asString(merged.podcastGuid, EMPTY_DRAFT.podcastGuid),
    softwareVersion: asString(merged.softwareVersion, EMPTY_DRAFT.softwareVersion),
    softwareLicense: asString(merged.softwareLicense, EMPTY_DRAFT.softwareLicense),
    softwareRepositoryUrl: asString(merged.softwareRepositoryUrl, EMPTY_DRAFT.softwareRepositoryUrl),
    softwareDownloadUrl: asString(merged.softwareDownloadUrl, EMPTY_DRAFT.softwareDownloadUrl),
    softwareChangelogMd: asString(merged.softwareChangelogMd, EMPTY_DRAFT.softwareChangelogMd),
    softwareRequirementsMd: asString(merged.softwareRequirementsMd, EMPTY_DRAFT.softwareRequirementsMd),
    softwarePlatform: asString(merged.softwarePlatform, EMPTY_DRAFT.softwarePlatform),
    softwareArchitecture: asString(merged.softwareArchitecture, EMPTY_DRAFT.softwareArchitecture),
  };
}

function draftFromPost(post: Post): PostDraftData {
  return {
    slug: post.slug ?? '',
    postType: post.post_type ?? 'post',
    title: post.title ?? '',
    summary: post.summary ?? '',
    contentMd: post.content_md ?? '',
    postStatus: post.status ?? 'draft',
    visibility: post.visibility ?? 'public',
    tutorialId: post.tutorial_id ?? '',
    chapterOrder: post.chapter_order ?? 0,
    featuredMediaId: post.featured_media_id ?? null,
    featuredImageUrl: post.featured_image_url ?? null,
    termInput: (post.term_slugs ?? []).join(', '),
    podcastAudioUrl: post.podcast?.audio_url ?? '',
    podcastAudioType: post.podcast?.audio_type ?? 'audio/mpeg',
    podcastDurationSeconds: post.podcast?.duration_seconds ?? undefined,
    podcastEpisodeNumber: post.podcast?.episode_number ?? undefined,
    podcastSeasonNumber: post.podcast?.season_number ?? undefined,
    podcastEpisodeType: post.podcast?.episode_type ?? '',
    podcastExplicit: post.podcast?.explicit ?? false,
    podcastGuid: post.podcast?.guid ?? '',
    softwareVersion: post.software?.version ?? '',
    softwareLicense: post.software?.license ?? '',
    softwareRepositoryUrl: post.software?.repository_url ?? '',
    softwareDownloadUrl: post.software?.download_url ?? '',
    softwareChangelogMd: post.software?.changelog_md ?? '',
    softwareRequirementsMd: post.software?.requirements_md ?? '',
    softwarePlatform: post.software?.platform ?? '',
    softwareArchitecture: post.software?.architecture ?? '',
  };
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

  const [slug, setSlug] = useState('');
  const [postType, setPostType] = useState<PostType>('post');
  const [title, setTitle] = useState('');
  const [summary, setSummary] = useState('');
  const [contentMd, setContentMd] = useState('');
  const [postStatus, setPostStatus] = useState<PostStatus>('draft');
  const [visibility, setVisibility] = useState<Visibility>('public');
  const [tutorialId, setTutorialId] = useState('');
  const [chapterOrder, setChapterOrder] = useState<number>(0);
  const [featuredMediaId, setFeaturedMediaId] = useState<string | null>(null);
  const [featuredImageUrl, setFeaturedImageUrl] = useState<string | null>(null);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [pickerPurpose, setPickerPurpose] = useState<'insert' | 'featured'>('insert');
  const contentRef = useRef<TextAreaRef | null>(null);
  const insertCursorRef = useRef<{ start: number; end: number } | null>(null);

  // Metadatos 1:1
  const [podcastAudioUrl, setPodcastAudioUrl] = useState('');
  const [podcastAudioType, setPodcastAudioType] = useState('audio/mpeg');
  const [podcastDurationSeconds, setPodcastDurationSeconds] = useState<number | undefined>(undefined);
  const [podcastEpisodeNumber, setPodcastEpisodeNumber] = useState<number | undefined>(undefined);
  const [podcastSeasonNumber, setPodcastSeasonNumber] = useState<number | undefined>(undefined);
  const [podcastEpisodeType, setPodcastEpisodeType] = useState('');
  const [podcastExplicit, setPodcastExplicit] = useState(false);
  const [podcastGuid, setPodcastGuid] = useState('');

  const [softwareVersion, setSoftwareVersion] = useState('');
  const [softwareLicense, setSoftwareLicense] = useState('');
  const [softwareRepositoryUrl, setSoftwareRepositoryUrl] = useState('');
  const [softwareDownloadUrl, setSoftwareDownloadUrl] = useState('');
  const [softwareChangelogMd, setSoftwareChangelogMd] = useState('');
  const [softwareRequirementsMd, setSoftwareRequirementsMd] = useState('');
  const [softwarePlatform, setSoftwarePlatform] = useState('');
  const [softwareArchitecture, setSoftwareArchitecture] = useState('');

  const [termInput, setTermInput] = useState('');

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
  const [baseline, setBaseline] = useState<PostDraftData>(EMPTY_DRAFT);
  const [pendingDraft, setPendingDraft] = useState<PostDraftData | null>(null);
  const savedRef = useRef(false);

  const deferredContent = useDeferredValue(contentMd);

  const draftKey = draftKeyForPost(postId);

  const currentDraftData: PostDraftData = useMemo(
    () => ({
      slug,
      postType,
      title,
      summary,
      contentMd,
      postStatus,
      visibility,
      tutorialId,
      chapterOrder,
      featuredMediaId,
      featuredImageUrl,
      termInput,
      podcastAudioUrl,
      podcastAudioType,
      podcastDurationSeconds,
      podcastEpisodeNumber,
      podcastSeasonNumber,
      podcastEpisodeType,
      podcastExplicit,
      podcastGuid,
      softwareVersion,
      softwareLicense,
      softwareRepositoryUrl,
      softwareDownloadUrl,
      softwareChangelogMd,
      softwareRequirementsMd,
      softwarePlatform,
      softwareArchitecture,
    }),
    [
      slug, postType, title, summary, contentMd, postStatus, visibility, tutorialId,
      chapterOrder, featuredMediaId, featuredImageUrl, termInput, podcastAudioUrl,
      podcastAudioType, podcastDurationSeconds, podcastEpisodeNumber, podcastSeasonNumber,
      podcastEpisodeType, podcastExplicit, podcastGuid, softwareVersion, softwareLicense,
      softwareRepositoryUrl, softwareDownloadUrl, softwareChangelogMd, softwareRequirementsMd,
      softwarePlatform, softwareArchitecture,
    ],
  );

  const baselineJson = useMemo(() => JSON.stringify(baseline), [baseline]);
  const isDirty = JSON.stringify(currentDraftData) !== baselineJson;
  const wordCount = useMemo(() => countWords(contentMd), [contentMd]);

  useDraftAutosave({
    key: draftKey,
    data: currentDraftData,
    enabled: !loading && !loadError && !saving && !savedRef.current && isDirty,
  });
  // SPA nav guard pendiente: requiere data router
  useUnsavedChangesWarning(isDirty);

  function applyDraftData(data: PostDraftData): void {
    setSlug(data.slug);
    setPostType(data.postType);
    setTitle(data.title);
    setSummary(data.summary);
    setContentMd(data.contentMd);
    setPostStatus(data.postStatus);
    setVisibility(data.visibility);
    setTutorialId(data.tutorialId);
    setChapterOrder(data.chapterOrder);
    setFeaturedMediaId(data.featuredMediaId);
    setFeaturedImageUrl(data.featuredImageUrl);
    setTermInput(data.termInput);
    setPodcastAudioUrl(data.podcastAudioUrl);
    setPodcastAudioType(data.podcastAudioType);
    setPodcastDurationSeconds(data.podcastDurationSeconds);
    setPodcastEpisodeNumber(data.podcastEpisodeNumber);
    setPodcastSeasonNumber(data.podcastSeasonNumber);
    setPodcastEpisodeType(data.podcastEpisodeType);
    setPodcastExplicit(data.podcastExplicit);
    setPodcastGuid(data.podcastGuid);
    setSoftwareVersion(data.softwareVersion);
    setSoftwareLicense(data.softwareLicense);
    setSoftwareRepositoryUrl(data.softwareRepositoryUrl);
    setSoftwareDownloadUrl(data.softwareDownloadUrl);
    setSoftwareChangelogMd(data.softwareChangelogMd);
    setSoftwareRequirementsMd(data.softwareRequirementsMd);
    setSoftwarePlatform(data.softwarePlatform);
    setSoftwareArchitecture(data.softwareArchitecture);
  }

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
        setSlug(post.slug ?? '');
        setPostType(post.post_type ?? 'post');
        setTitle(post.title ?? '');
        setSummary(post.summary ?? '');
        setContentMd(post.content_md ?? '');
        setFeaturedMediaId(post.featured_media_id ?? null);
        setFeaturedImageUrl(post.featured_image_url ?? null);
        setPostStatus(post.status ?? 'draft');
        setVisibility(post.visibility ?? 'public');
        setTutorialId(post.tutorial_id ?? '');
        setChapterOrder(post.chapter_order ?? 0);
        setPodcastAudioUrl(post.podcast?.audio_url ?? '');
        setPodcastAudioType(post.podcast?.audio_type ?? 'audio/mpeg');
        setPodcastDurationSeconds(post.podcast?.duration_seconds ?? undefined);
        setPodcastEpisodeNumber(post.podcast?.episode_number ?? undefined);
        setPodcastSeasonNumber(post.podcast?.season_number ?? undefined);
        setPodcastEpisodeType(post.podcast?.episode_type ?? '');
        setPodcastExplicit(post.podcast?.explicit ?? false);
        setPodcastGuid(post.podcast?.guid ?? '');
        setSoftwareVersion(post.software?.version ?? '');
        setSoftwareLicense(post.software?.license ?? '');
        setSoftwareRepositoryUrl(post.software?.repository_url ?? '');
        setSoftwareDownloadUrl(post.software?.download_url ?? '');
        setSoftwareChangelogMd(post.software?.changelog_md ?? '');
        setSoftwareRequirementsMd(post.software?.requirements_md ?? '');
        setSoftwarePlatform(post.software?.platform ?? '');
        setSoftwareArchitecture(post.software?.architecture ?? '');
        setTermInput((post.term_slugs ?? []).join(', '));
        const loaded = draftFromPost(post);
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
  }, [postId]);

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

  function handleCancel(): void {
    if (isDirty) {
      let proceed = true;
      try {
        proceed = window.confirm('Tienes cambios sin guardar. ¿Seguro que quieres salir sin guardarlos?');
      } catch {
        proceed = true;
      }
      if (!proceed) return;
    }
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
    <div style={{ marginBottom: '1rem' }}>
      <label htmlFor="post-title">Título</label>
      <Input
        id="post-title"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        status={titleError ? 'error' : undefined}
        aria-invalid={titleError ? true : undefined}
        aria-describedby={titleError ? 'post-title-error' : undefined}
        placeholder="Título del post"
      />
      {titleError ? (
        <div id="post-title-error" style={{ color: '#ff4d4f' }}>
          {titleError}
        </div>
      ) : null}
    </div>
  );

  const contentEditor = (
    <div style={{ marginBottom: '1rem' }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: '0.75rem', flexWrap: 'wrap' }}>
        <label htmlFor="post-content">Contenido (Markdown)</label>
        <div style={{ display: 'flex', alignItems: 'center', gap: '0.5rem', flexWrap: 'wrap' }}>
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
      </div>

      {viewMode !== 'preview' ? (
        <div style={{ marginTop: '0.5rem' }}>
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
            border: `1px solid ${token.colorBorderSecondary}`,
            borderRadius: token.borderRadius,
            padding: '0.75rem 1rem',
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
              padding: '0.75rem 1rem',
              minHeight: '18rem',
              background: token.colorBgContainer,
            }}
          >
            <h3 style={{ marginTop: 0 }}>Vista previa</h3>
            <MarkdownPreview markdown={deferredContent} />
          </div>
        </div>
      )}
    </div>
  );

  const settingsPanel = (
    <div>
      <div style={{ marginBottom: '1rem' }}>
        <label htmlFor="post-slug">Slug</label>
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
          <div id="post-slug-error" style={{ color: '#ff4d4f' }}>
            {slugError}
          </div>
        ) : null}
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
          <div id="post-visibility-error" style={{ color: '#ff4d4f' }}>
            {visibilityError}
          </div>
        ) : null}
      </div>

      <div style={{ marginBottom: '1rem' }}>
        <span>Imagen destacada</span>
        <div
          style={{
            display: 'flex',
            flexDirection: 'column',
            gap: '0.5rem',
            marginTop: '0.25rem',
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
        <label htmlFor="post-tutorial">Tutorial ID</label>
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
          <div id="post-tutorial-error" style={{ color: '#ff4d4f' }}>
            {tutorialError}
          </div>
        ) : null}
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

      {/* TODO(follow-up): hash + preservar-en-ausencia en backend */}

      <div style={{ marginBottom: '1rem' }}>
        <label htmlFor="post-terms">Términos</label>
        <Input
          id="post-terms"
          value={termInput}
          onChange={(e) => setTermInput(e.target.value)}
          onKeyDown={handleTermsKeyDown}
          placeholder="react, rust… (separadas por coma o Enter)"
        />
      </div>

      {postType === 'podcast' ? (
        <section style={{ marginBottom: '1rem' }}>
          <h3>Metadatos de podcast</h3>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="podcast-audio-url">URL de audio</label>
            <Input
              id="podcast-audio-url"
              value={podcastAudioUrl}
              onChange={(e) => setPodcastAudioUrl(e.target.value)}
              status={podcastAudioUrlError ? 'error' : undefined}
              aria-invalid={podcastAudioUrlError ? true : undefined}
              aria-describedby={podcastAudioUrlError ? 'podcast-audio-url-error' : undefined}
              placeholder="https://…/episodio.mp3"
            />
            {podcastAudioUrlError ? (
              <div id="podcast-audio-url-error" style={{ color: '#ff4d4f' }}>
                {podcastAudioUrlError}
              </div>
            ) : null}
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="podcast-audio-type">Tipo de audio</label>
            <Input
              id="podcast-audio-type"
              value={podcastAudioType}
              onChange={(e) => setPodcastAudioType(e.target.value)}
              placeholder="audio/mpeg"
            />
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="podcast-duration">Duración (segundos)</label>
            <InputNumber
              id="podcast-duration"
              value={podcastDurationSeconds}
              onChange={(value) => setPodcastDurationSeconds(value ?? undefined)}
              min={0}
              style={{ width: '100%' }}
            />
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="podcast-episode-number">Número de episodio</label>
            <InputNumber
              id="podcast-episode-number"
              value={podcastEpisodeNumber}
              onChange={(value) => setPodcastEpisodeNumber(value ?? undefined)}
              min={0}
              style={{ width: '100%' }}
            />
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="podcast-season-number">Número de temporada</label>
            <InputNumber
              id="podcast-season-number"
              value={podcastSeasonNumber}
              onChange={(value) => setPodcastSeasonNumber(value ?? undefined)}
              min={0}
              style={{ width: '100%' }}
            />
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="podcast-episode-type">Tipo de episodio</label>
            <Input
              id="podcast-episode-type"
              value={podcastEpisodeType}
              onChange={(e) => setPodcastEpisodeType(e.target.value)}
              placeholder="full, trailer, bonus…"
            />
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="podcast-explicit">Explícito</label>
            <div>
              <Switch
                id="podcast-explicit"
                aria-label="Explícito"
                checked={podcastExplicit}
                onChange={(checked) => setPodcastExplicit(checked)}
              />
            </div>
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="podcast-guid">GUID</label>
            <Input
              id="podcast-guid"
              value={podcastGuid}
              onChange={(e) => setPodcastGuid(e.target.value)}
              placeholder="Identificador estable (opcional)"
            />
          </div>
        </section>
      ) : null}

      {postType === 'software' ? (
        <section style={{ marginBottom: '1rem' }}>
          <h3>Metadatos de software</h3>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="software-version">Versión</label>
            <Input
              id="software-version"
              value={softwareVersion}
              onChange={(e) => setSoftwareVersion(e.target.value)}
              status={softwareVersionError ? 'error' : undefined}
              aria-invalid={softwareVersionError ? true : undefined}
              aria-describedby={softwareVersionError ? 'software-version-error' : undefined}
              placeholder="1.0.0"
            />
            {softwareVersionError ? (
              <div id="software-version-error" style={{ color: '#ff4d4f' }}>
                {softwareVersionError}
              </div>
            ) : null}
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="software-license">Licencia</label>
            <Input
              id="software-license"
              value={softwareLicense}
              onChange={(e) => setSoftwareLicense(e.target.value)}
              placeholder="MIT, GPL-3.0…"
            />
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="software-repository-url">URL del repositorio</label>
            <Input
              id="software-repository-url"
              value={softwareRepositoryUrl}
              onChange={(e) => setSoftwareRepositoryUrl(e.target.value)}
              placeholder="https://…"
            />
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="software-download-url">URL de descarga</label>
            <Input
              id="software-download-url"
              value={softwareDownloadUrl}
              onChange={(e) => setSoftwareDownloadUrl(e.target.value)}
              placeholder="https://…"
            />
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="software-changelog">Changelog (Markdown)</label>
            <Input.TextArea
              id="software-changelog"
              value={softwareChangelogMd}
              onChange={(e) => setSoftwareChangelogMd(e.target.value)}
              rows={4}
              placeholder="## Cambios"
            />
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="software-requirements">Requisitos</label>
            <Input.TextArea
              id="software-requirements"
              value={softwareRequirementsMd}
              onChange={(e) => setSoftwareRequirementsMd(e.target.value)}
              rows={3}
              placeholder="Requisitos de ejecución"
            />
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="software-platform">Plataforma</label>
            <Input
              id="software-platform"
              value={softwarePlatform}
              onChange={(e) => setSoftwarePlatform(e.target.value)}
              placeholder="linux, macos, windows…"
            />
          </div>

          <div style={{ marginBottom: '1rem' }}>
            <label htmlFor="software-architecture">Arquitectura</label>
            <Input
              id="software-architecture"
              value={softwareArchitecture}
              onChange={(e) => setSoftwareArchitecture(e.target.value)}
              placeholder="x86_64, aarch64…"
            />
          </div>
        </section>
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
                padding: '1rem',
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

      <MediaPicker
        open={pickerOpen}
        title={pickerPurpose === 'insert' ? 'Insertar imagen' : 'Seleccionar imagen destacada'}
        onCancel={closePicker}
        onSelect={handlePickerSelect}
      />
    </div>
  );
}
