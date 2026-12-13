import type { Post, PostStatus, PostType, Visibility } from '../../types/content';

export const POST_TYPES: PostType[] = ['post', 'page', 'tutorial', 'chapter', 'podcast', 'software', 'note'];
export const POST_STATUSES: PostStatus[] = ['draft', 'published', 'archived'];
export const VISIBILITIES: Visibility[] = ['public', 'private', 'password'];
/** Tipos que renderizan con plantilla de detalle pública editable en el editor. */
export const TEMPLATE_POST_TYPES: PostType[] = ['post', 'page', 'note'];
/**
 * Plantillas de detalle seleccionables en el editor: subconjunto de las que
 * devuelve `GET /api/admin/templates` que el backend valida como override.
 */
export const SELECTABLE_DETAIL_TEMPLATE_NAMES: readonly string[] = [
  'detail.html',
  'podcast.html',
  'software.html',
  'tutorial.html',
  'chapter.html',
];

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
  metaTitle: string;
  metaDescription: string;
  canonicalUrl: string;
  ogTitle: string;
  ogDescription: string;
  ogImageId: string | null;
  ogImageUrl: string | null;
  robotsNoindex: boolean;
  focusKeyword: string;
  templateName: string | null;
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

export const EMPTY_DRAFT: PostDraftData = {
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
  metaTitle: '',
  metaDescription: '',
  canonicalUrl: '',
  ogTitle: '',
  ogDescription: '',
  ogImageId: null,
  ogImageUrl: null,
  robotsNoindex: false,
  focusKeyword: '',
  templateName: null,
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

export function normalizeDraft(partial: Partial<PostDraftData>): PostDraftData {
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
    metaTitle: asString(merged.metaTitle, EMPTY_DRAFT.metaTitle),
    metaDescription: asString(merged.metaDescription, EMPTY_DRAFT.metaDescription),
    canonicalUrl: asString(merged.canonicalUrl, EMPTY_DRAFT.canonicalUrl),
    ogTitle: asString(merged.ogTitle, EMPTY_DRAFT.ogTitle),
    ogDescription: asString(merged.ogDescription, EMPTY_DRAFT.ogDescription),
    ogImageId:
      typeof merged.ogImageId === 'string' || merged.ogImageId === null
        ? merged.ogImageId
        : EMPTY_DRAFT.ogImageId,
    ogImageUrl:
      typeof merged.ogImageUrl === 'string' || merged.ogImageUrl === null
        ? merged.ogImageUrl
        : EMPTY_DRAFT.ogImageUrl,
    robotsNoindex:
      typeof merged.robotsNoindex === 'boolean'
        ? merged.robotsNoindex
        : EMPTY_DRAFT.robotsNoindex,
    focusKeyword: asString(merged.focusKeyword, EMPTY_DRAFT.focusKeyword),
    // Trim alineado con la normalización backend (vacío/solo espacios = null)
    // y sin template invisible: fuera de TEMPLATE_POST_TYPES no se conserva.
    templateName:
      typeof merged.templateName === 'string' &&
      merged.templateName.trim() &&
      TEMPLATE_POST_TYPES.includes(postType)
        ? merged.templateName.trim()
        : null,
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

export function draftFromPost(post: Post): PostDraftData {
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
    metaTitle: post.meta_title ?? '',
    metaDescription: post.meta_description ?? '',
    canonicalUrl: post.canonical_url ?? '',
    ogTitle: post.og_title ?? '',
    ogDescription: post.og_description ?? '',
    ogImageId: post.og_image_id ?? null,
    // El backend no devuelve URL de la imagen OG: la vista previa cae a la destacada.
    ogImageUrl: null,
    robotsNoindex: (post.robots_noindex ?? 0) !== 0,
    focusKeyword: post.focus_keyword ?? '',
    templateName: post.template_name ?? null,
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
