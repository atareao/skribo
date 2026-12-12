function sanitizeAltText(text: string): string {
  const collapsed = text
    .replace(/[\r\n]+/g, ' ')
    .replace(/[[\]]/g, '')
    .trim();
  const max = 200;
  return collapsed.length > max ? collapsed.slice(0, max).trimEnd() : collapsed;
}

function sanitizeMediaUrl(url: string): string {
  return url.trim().replace(/\(/g, '%28').replace(/\)/g, '%29').replace(/\s/g, '%20');
}

export function buildMediaMarkdown(altText: string, url: string): string {
  const alt = sanitizeAltText(altText);
  const safeUrl = sanitizeMediaUrl(url);
  return `![${alt}](${safeUrl})`;
}
