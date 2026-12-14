/**
 * Helpers compartidos para la UI de Temas CSS (lista, nuevo, editar).
 * Mismos patrones de validación que el backend.
 *
 * Incluye el helper de vista previa compartido por New y Edit: una sola
 * fuente de verdad para el documento `srcDoc`, con sandbox vacío
 * (`sandbox=""`) en ambos casos — sin scripts del mismo origen.
 */

export const PREVIEW_BODY =
  '<article>' +
  '<h1>Título de ejemplo</h1>' +
  '<h2>Subtítulo de ejemplo</h2>' +
  '<p>Esto es un párrafo de ejemplo con <a href="#">un enlace</a> para comprobar tipografía, márgenes y colores del tema CSS.</p>' +
  '<ul><li>Primer elemento de la lista</li><li>Segundo elemento de la lista</li></ul>' +
  '</article>';

export function buildPreviewDoc(css: string): string {
  return (
    '<!doctype html><html lang="es"><head><meta charset="utf-8">' +
    `<style>${css}</style>` +
    `</head><body>${PREVIEW_BODY}</body></html>`
  );
}

export const CSS_THEME_NAME_PATTERN = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
export const CSS_THEME_NAME_MAXLEN = 64;

export const CSS_THEME_NAME_ERROR =
  'Nombre no válido: usa minúsculas, dígitos y guiones (p. ej. mi-tema). Máx. 64 caracteres. "active" está reservado.';

export function isValidCssThemeName(name: string): boolean {
  const trimmed = name.trim();
  if (trimmed.length === 0 || trimmed.length > CSS_THEME_NAME_MAXLEN) return false;
  if (trimmed === 'active') return false; // reservado por el backend
  return CSS_THEME_NAME_PATTERN.test(trimmed);
}

export const STARTER_CSS = `/* Tema CSS base para skribo */
:root {
  /* Colores principales */
  --color-text: #1a1a1a;
  --color-text-muted: #555;
  --color-bg: #ffffff;
  --color-bg-alt: #f5f5f5;
  --color-primary: #2563eb;
  --color-primary-hover: #1d4ed8;
  --color-border: #e5e5e5;
  --color-focus: #2563eb;

  /* Tipografía */
  --font-sans: system-ui, -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif;
  --font-mono: ui-monospace, SFMono-Regular, 'SF Mono', Menlo, monospace;
  --base-size: 1rem;
  --line-height: 1.6;
}

@media (prefers-color-scheme: dark) {
  :root {
    --color-text: #e5e5e5;
    --color-text-muted: #a3a3a3;
    --color-bg: #121212;
    --color-bg-alt: #1e1e1e;
    --color-primary: #60a5fa;
    --color-primary-hover: #93c5fd;
    --color-border: #333;
    --color-focus: #60a5fa;
  }
}

html {
  font-family: var(--font-sans);
  font-size: var(--base-size);
  line-height: var(--line-height);
  color: var(--color-text);
  background-color: var(--color-bg);
  -webkit-font-smoothing: antialiased;
  -moz-osx-font-smoothing: grayscale;
}

body {
  margin: 0;
  min-height: 100vh;
}

a {
  color: var(--color-primary);
  text-decoration: underline;
  text-underline-offset: 2px;
}

a:hover {
  color: var(--color-primary-hover);
}

h1, h2, h3, h4, h5, h6 {
  margin-top: 2rem;
  margin-bottom: 1rem;
  line-height: 1.3;
  font-weight: 600;
  color: var(--color-text);
}

h1 { font-size: 2.5rem; }
h2 { font-size: 2rem; }
h3 { font-size: 1.5rem; }

p {
  margin: 1rem 0;
}

ul, ol {
  margin: 1rem 0;
  padding-left: 1.5rem;
}

li {
  margin: 0.5rem 0;
}

code {
  font-family: var(--font-mono);
  font-size: 0.9em;
  background: var(--color-bg-alt);
  padding: 0.15em 0.35em;
  border-radius: 3px;
}

pre {
  background: var(--color-bg-alt);
  border: 1px solid var(--color-border);
  border-radius: 6px;
  padding: 1rem;
  overflow-x: auto;
  margin: 1rem 0;
}

pre code {
  background: transparent;
  padding: 0;
  font-size: 0.875rem;
}

blockquote {
  margin: 1.5rem 0;
  padding: 0.5rem 1rem;
  border-left: 4px solid var(--color-primary);
  background: var(--color-bg-alt);
  font-style: italic;
  color: var(--color-text-muted);
}

img {
  max-width: 100%;
  height: auto;
  border-radius: 6px;
}

hr {
  border: none;
  border-top: 1px solid var(--color-border);
  margin: 2rem 0;
}

table {
  width: 100%;
  border-collapse: collapse;
  margin: 1rem 0;
}

th, td {
  border: 1px solid var(--color-border);
  padding: 0.5rem 1rem;
  text-align: left;
}

th {
  background: var(--color-bg-alt);
  font-weight: 600;
}

input, textarea, select, button {
  font-family: inherit;
  font-size: inherit;
}

button {
  cursor: pointer;
}

:focus-visible {
  outline: 2px solid var(--color-focus);
  outline-offset: 2px;
}

/* Utilidades */
.visually-hidden {
  position: absolute;
  width: 1px;
  height: 1px;
  padding: 0;
  margin: -1px;
  overflow: hidden;
  clip: rect(0, 0, 0, 0);
  white-space: nowrap;
  border: 0;
}`;