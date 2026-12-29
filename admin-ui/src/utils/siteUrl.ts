/**
 * Utilidades para reescribir URLs propias del sitio en la vista previa
 * Markdown del admin.
 *
 * El contenido migrado de WordPress referencia URLs absolutas como
 * `https://<site>/wp-content/uploads/...`. La previsualización local no
 * resuelve ese dominio, pero la propia instancia de skribo sirve esas rutas
 * (la ruta pública `/wp-content/uploads/*` preserva las URLs originales),
 * así que en la vista previa se reescriben a relativas. El contenido
 * guardado NO se toca: solo cambia el render de la previsualización.
 */

/** Origen de `siteUrl` (`https://site.com/` → `https://site.com`); null si es inválido. */
export function siteOrigin(siteUrl?: string | null): string | null {
  if (!siteUrl) return null;
  try {
    return new URL(siteUrl).origin;
  } catch {
    return null;
  }
}

/**
 * Reescribe a relativos los objetivos `](url)` de Markdown (imágenes y
 * enlaces) que pertenecen a `origin`. No toca texto plano: solo el objetivo
 * entre paréntesis tras `](`. Los objetivos con título (`](url "T")`) se
 * conservan íntegros salvo la URL.
 */
export function rewriteMarkdownTargets(markdown: string, origin: string): string {
  return markdown.replace(/\]\(([^)\s]+)/g, (match, url: string) =>
    url.startsWith(`${origin}/`) ? `](${url.slice(origin.length)}` : match,
  );
}