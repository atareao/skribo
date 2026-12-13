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

