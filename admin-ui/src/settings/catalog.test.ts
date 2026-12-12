import { describe, expect, it } from 'vitest';
import {
  CATEGORY_LABELS,
  SETTING_META,
  categoryLabel,
  labelFor,
  tooltipFor,
} from './catalog';

const EXPECTED_KEYS = [
  'general.site_title',
  'general.site_description',
  'general.site_url',
  'general.author_name',
  'general.language',
  'general.timezone',
  'general.posts_per_page',
  'general.log_level',
  'auth.oidc_issuer',
  'auth.oidc_client_id',
  'auth.oidc_client_secret',
  'auth.oidc_redirect_uri',
  'auth.admin_email',
  'auth.session_secret',
  'auth.setup_completed',
  'mcp.enabled',
  'mcp.transport',
  'mcp.http_path',
  'mcp.bearer_token',
  'media.max_size_mb',
  'media.allowed_mime_types',
  'media.thumbnail_widths',
  'matrix.enabled',
  'matrix.homeserver',
  'matrix.room_id',
  'matrix.access_token',
  'valet.enabled',
  'valet.endpoint',
  'valet.api_key',
  'mastodon.enabled',
  'mastodon.instance_url',
  'mastodon.client_id',
  'mastodon.client_secret',
  'mastodon.access_token',
  'opengist.enabled',
  'opengist.instance_url',
  'opengist.api_token',
  'umami.enabled',
  'umami.script_url',
  'umami.website_id',
  'mail.enabled',
  'mail.api_url',
  'mail.api_key',
  'mail.from_email',
  'mail.from_name',
] as const;

const EXPECTED_CATEGORIES = [
  'general',
  'auth',
  'mcp',
  'media',
  'matrix',
  'valet',
  'mastodon',
  'opengist',
  'umami',
  'mail',
] as const;

describe('settings catalog', () => {
  it('cubre exactamente las categorías y claves conocidas', () => {
    expect(Object.keys(CATEGORY_LABELS).sort()).toEqual([...EXPECTED_CATEGORIES].sort());
    expect(Object.keys(SETTING_META).sort()).toEqual([...EXPECTED_KEYS].sort());
  });

  it('toda clave conocida tiene etiqueta y tooltip no vacíos', () => {
    for (const key of EXPECTED_KEYS) {
      const meta = SETTING_META[key];
      expect(meta, `falta meta para ${key}`).toBeDefined();
      expect(meta.label.trim().length, `etiqueta vacía en ${key}`).toBeGreaterThan(0);
      expect(meta.tooltip.trim().length, `tooltip vacío en ${key}`).toBeGreaterThan(0);
    }
  });

  it('toda categoría conocida tiene nombre legible no vacío', () => {
    for (const cat of EXPECTED_CATEGORIES) {
      expect(CATEGORY_LABELS[cat].trim().length).toBeGreaterThan(0);
    }
  });

  it('labelFor/tooltipFor devuelven meta conocida', () => {
    expect(labelFor('general.site_url')).toBe('URL del sitio');
    expect(tooltipFor('general.site_url')).toContain('https://');
    expect(labelFor('general.posts_per_page')).toBe('Posts por página');
  });

  it('labelFor/tooltipFor hacen fallback para claves no catalogadas', () => {
    expect(labelFor('desconocida.foo_bar')).toBe('desconocida.foo_bar');
    expect(tooltipFor('desconocida.foo_bar')).toBe('');
  });

  it('categoryLabel devuelve nombre legible y fallback capitalizado', () => {
    expect(categoryLabel('general')).toBe('General');
    expect(categoryLabel('auth')).toBe('Autenticación');
    expect(categoryLabel('custom_cat')).toBe('Custom_cat');
    expect(categoryLabel('')).toBe('');
  });
});
