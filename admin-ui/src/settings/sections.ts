/**
 * Secciones lógicas del formulario de configuración: agrupan las categorías
 * reales del backend (`all_settings_meta` en `src/api.rs`) en pestañas
 * legibles (sitio, multimedia, OIDC, integraciones…).
 */
import type { SettingValue } from '../types/content';
import { categoryLabel, labelFor } from './catalog';

export interface SettingsSectionDef {
  key: string;
  label: string;
  categories: readonly string[];
}

export const SETTINGS_SECTIONS: readonly SettingsSectionDef[] = [
  { key: 'general', label: 'General', categories: ['general'] },
  { key: 'seo', label: 'SEO', categories: ['seo'] },
  { key: 'media', label: 'Multimedia', categories: ['media'] },
  { key: 'auth', label: 'Autenticación (OIDC)', categories: ['auth'] },
  {
    key: 'integrations',
    label: 'Integraciones',
    categories: ['matrix', 'valet', 'mastodon', 'opengist', 'umami', 'mail', 'mcp'],
  },
  { key: 'contact', label: 'Contacto', categories: ['contact'] },
];

export interface SettingsCategoryGroup {
  category: string;
  label: string;
  items: SettingValue[];
}

export interface SettingsSectionGroup {
  key: string;
  label: string;
  categories: SettingsCategoryGroup[];
}

function sortItems(items: readonly SettingValue[]): SettingValue[] {
  return [...items].sort((a, b) => labelFor(a.key).localeCompare(labelFor(b.key), 'es'));
}

function groupOf(category: string, items: readonly SettingValue[]): SettingsCategoryGroup {
  return { category, label: categoryLabel(category), items: sortItems(items) };
}

/**
 * Resuelve las secciones a partir de las categorías recibidas de la API.
 * - Solo se incluyen categorías con settings.
 * - Dentro de cada categoría los campos se ordenan por etiqueta amigable.
 * - Las categorías desconocidas (no listadas en `SETTINGS_SECTIONS`) se
 *   añaden al final como secciones propias, para no ocultar settings nuevos.
 */
export function resolveSections(
  categories: Record<string, SettingValue[]>,
): SettingsSectionGroup[] {
  const known = new Set(SETTINGS_SECTIONS.flatMap((s) => s.categories));
  const sections: SettingsSectionGroup[] = [];

  for (const def of SETTINGS_SECTIONS) {
    const groups = def.categories
      .filter((cat) => (categories[cat]?.length ?? 0) > 0)
      .map((cat) => groupOf(cat, categories[cat]));
    if (groups.length > 0) {
      sections.push({ key: def.key, label: def.label, categories: groups });
    }
  }

  const leftovers = Object.keys(categories)
    .filter((cat) => !known.has(cat) && (categories[cat]?.length ?? 0) > 0)
    .sort((a, b) => categoryLabel(a).localeCompare(categoryLabel(b), 'es'));
  for (const cat of leftovers) {
    sections.push({
      key: `extra:${cat}`,
      label: categoryLabel(cat),
      categories: [groupOf(cat, categories[cat])],
    });
  }

  return sections;
}
