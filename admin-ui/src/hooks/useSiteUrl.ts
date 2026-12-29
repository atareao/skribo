import { useSettings } from './useSettings';

/**
 * Valor de `general.site_url` (cacheado por react-query con la clave
 * `settings`): se usa para reescribir a relativas, en la vista previa
 * Markdown, las URLs absolutas que pertenecen al propio sitio.
 */
export function useSiteUrl(): string | undefined {
  const { data } = useSettings();
  const value = data?.categories?.general?.find((s) => s.key === 'general.site_url')?.value;
  return value || undefined;
}