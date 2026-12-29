/**
 * Tipos de dominio de contenido (espejo de `src/content/models.rs`).
 * La API admin expone CRUD en `/api/admin/posts`.
 */

export type PostType =
  | 'post'
  | 'page'
  | 'tutorial'
  | 'chapter'
  | 'podcast'
  | 'software'
  | 'note';

export type PostStatus = 'draft' | 'published' | 'archived';

export type Visibility = 'public' | 'private' | 'password';

export interface Post {
  id: string;
  slug: string;
  post_type: PostType;
  title: string;
  summary?: string | null;
  content_md: string;
  content_html: string;
  status: PostStatus;
  visibility: Visibility;
  password_hash?: string | null;
  published_at?: string | null;
  created_at: string;
  updated_at: string;
  tutorial_id?: string | null;
  chapter_order: number;
  featured_media_id?: string | null;
  featured_image_url?: string | null;
  // Campos SEO (override opcional; si no se definen, se derivan en render).
  // `robots_noindex` lo serializa el backend como i64 (0/1), no boolean.
  meta_title?: string | null;
  meta_description?: string | null;
  canonical_url?: string | null;
  og_title?: string | null;
  og_description?: string | null;
  og_image_id?: string | null;
  robots_noindex?: number;
  focus_keyword?: string | null;
  // Plantilla pública opcional; null/ausente = automática por tipo.
  template_name?: string | null;
  podcast?: PodcastMeta | null;
  software?: SoftwareMeta | null;
  term_slugs?: string[];
}

export interface PodcastMeta {
  audio_url: string;
  audio_type?: string;
  duration_seconds?: number;
  episode_number?: number | null;
  season_number?: number | null;
  episode_type?: string | null;
  explicit?: boolean;
  guid?: string | null;
}

export interface SoftwareMeta {
  version: string;
  license?: string | null;
  repository_url?: string | null;
  download_url?: string | null;
  changelog_md?: string | null;
  requirements_md?: string | null;
  platform?: string | null;
  architecture?: string | null;
}

export interface NewPost {
  slug: string;
  post_type: PostType;
  title: string;
  summary?: string | null;
  content_md?: string;
  status?: PostStatus;
  visibility?: Visibility;
  tutorial_id?: string | null;
  chapter_order?: number;
  password_hash?: string;
  featured_media_id?: string | null;
  // Campos SEO (override opcional). `robots_noindex` va como i64 0/1.
  meta_title?: string | null;
  meta_description?: string | null;
  canonical_url?: string | null;
  og_title?: string | null;
  og_description?: string | null;
  og_image_id?: string | null;
  robots_noindex?: 0 | 1;
  focus_keyword?: string | null;
  // Plantilla pública opcional; null = automática por tipo.
  template_name?: string | null;
  podcast?: PodcastMeta | null;
  software?: SoftwareMeta | null;
  term_slugs?: string[];
}

export interface ListPostsResponse {
  items: Post[];
  total: number;
  limit: number;
  offset: number;
}

/** Máscara literal que usa el backend para secretos (12 bullets). */
export const MASKED_SECRET = '••••••••••••';

export interface SettingValue {
  key: string;
  value?: string;
  is_secret: boolean;
  category: string;
  description?: string;
  has_value?: boolean;
  masked?: string;
}

export interface SettingsResponse {
  categories: Record<string, SettingValue[]>;
}

export interface SettingsTestResult {
  ok: boolean;
  error?: string;
}

export interface MediaVariant {
  width: number;
  height: number;
  path: string;
  url: string;
  size_bytes: number;
}

export interface MediaFile {
  id: string;
  filename: string;
  original_name: string;
  mime_type: string;
  size_bytes: number;
  width: number | null;
  height: number | null;
  alt_text: string | null;
  caption: string | null;
  post_id: string | null;
  sha256?: string | null;
  variants: MediaVariant[];
  url: string;
  created_at: string;
  updated_at: string;
}

export interface MediaListResponse {
  items: MediaFile[];
  total: number;
  limit: number;
  offset: number;
}


// --- Series / Episodes / Pages / Comments (admin API series-episodes model) ---

export type SeriesType = 'post' | 'podcast' | 'show';
export type SeriesStatus = 'draft' | 'published' | 'archived';

export interface Series {
  id: number;
  slug: string;
  type: SeriesType;
  title: string;
  description?: string | null;
  description_html?: string | null;
  cover_image?: string | null;
  seo_title?: string | null;
  seo_description?: string | null;
  seo_json_ld?: string | null;
  intro_content_md?: string | null;
  intro_content_html?: string | null;
  allow_comments_on_intro: boolean;
  default_season: number;
  /** Plantilla de la landing de serie (nombre de plantilla embebida o ad-hoc). */
  template: string;
  /** Plantilla para episodios nuevos de esta serie; null = automática. */
  episode_template: string | null;
  status: SeriesStatus;
  sort_order?: number;
  created_at?: string;
  updated_at?: string;
  /** Número de episodios de la serie (solo lo rellena el listado de admin). */
  episodes_count?: number;
  /** Fecha del último episodio (solo lo rellena el listado de admin); null si no hay. */
  last_episode_at?: string | null;
}

export interface NewSeriesPayload {
  slug: string;
  type: string;
  title: string;
  description?: string | null;
  description_html?: string | null;
  cover_image?: string | null;
  seo_title?: string | null;
  seo_description?: string | null;
  seo_json_ld?: string | null;
  intro_content_md?: string | null;
  intro_content_html?: string | null;
  allow_comments_on_intro?: boolean;
  default_season?: number;
  /** Plantilla de la landing de serie; null = automática. */
  template?: string | null;
  /** Plantilla para episodios nuevos; null = automática. */
  episode_template?: string | null;
  status: string;
}

export interface ListSeriesResponse {
  items: Series[];
  total: number;
  limit: number;
  offset: number;
}

export interface ReorderSeriesPayload {
  series_orders: { id: number; sort_order: number }[];
}

export type EpisodeStatus = 'draft' | 'published' | 'archived' | 'scheduled';

export interface Episode {
  id: number;
  series_id: number;
  number: number;
  season: number;
  slug: string;
  title: string;
  content_md: string;
  content_html?: string | null;
  excerpt?: string | null;
  seo_title?: string | null;
  seo_description?: string | null;
  seo_json_ld?: string | null;
  status: EpisodeStatus;
  /** Plantilla del episodio; null/ausente = automática. */
  template?: string | null;
  published_at?: string | null;
  scheduled_at?: string | null;
  meta?: Record<string, unknown> | null;
  sort_order?: number;
  created_at?: string;
  updated_at?: string;
}

/** Vecino ligero para la navegación anterior/siguiente del editor. */
export interface EpisodeNeighbor {
  id: number;
  title: string;
  slug: string;
  season: number;
  number: number;
}

/** Respuesta de GET /api/admin/episodes/by-slug/:series_slug/:episode_slug. */
export interface EpisodeWithNeighbors {
  episode: Episode;
  prev: EpisodeNeighbor | null;
  next: EpisodeNeighbor | null;
}

export interface NewEpisodePayload {
  number?: number | null;
  season?: number | null;
  slug?: string | null;
  title: string;
  content_md: string;
  content_html?: string | null;
  excerpt?: string | null;
  seo_title?: string | null;
  seo_description?: string | null;
  seo_json_ld?: string | null;
  status?: string | null;
  published_at?: string | null;
  series_id?: number | null;
  scheduled_at?: string | null;
  meta?: Record<string, unknown> | null;
  /** Plantilla del episodio; null/ausente = automática. */
  template?: string | null;
}

export interface ListEpisodesResponse {
  items: Episode[];
  total: number;
  limit: number;
  offset: number;
}

export interface ReorderEpisodesPayload {
  episode_orders: { id: number; sort_order: number }[];
}

export type PageStatus = 'draft' | 'published' | 'archived';

export interface Page {
  id: string;
  slug: string;
  title: string;
  content_md: string;
  content_html?: string | null;
  seo_title?: string | null;
  seo_description?: string | null;
  seo_json_ld?: string | null;
  status: PageStatus;
  template: string;
  created_at?: string;
  updated_at?: string;
}

export interface NewPagePayload {
  slug: string;
  title: string;
  content_md: string;
  content_html?: string | null;
  seo_title?: string | null;
  seo_description?: string | null;
  seo_json_ld?: string | null;
  status: string;
  template: string;
}

export interface ListPagesResponse {
  items: Page[];
  total: number;
  limit: number;
  offset: number;
}

export type CommentStatus = 'pending' | 'approved' | 'spam';

export interface Comment {
  id: number;
  episode_id?: number | null;
  page_id?: number | null;
  parent_id?: number | null;
  author_name: string;
  author_email?: string | null;
  author_url?: string | null;
  content_md: string;
  content_html?: string | null;
  status: CommentStatus;
  created_at?: string;
  updated_at?: string;
}

export interface ListCommentsResponse {
  items: Comment[];
  total: number;
  page: number;
  per_page: number;
}

export interface ReplyPayload {
  content_md: string;
  author_name?: string | null;
}
