export type MarkdownAction =
  | 'h1'
  | 'h2'
  | 'h3'
  | 'bold'
  | 'italic'
  | 'link'
  | 'list'
  | 'quote'
  | 'code'
  | 'image';

export interface SelectionRange {
  start: number;
  end: number;
}

export interface FormatResult {
  value: string;
  selectionStart: number;
  selectionEnd: number;
}

function wrapInline(
  value: string,
  range: SelectionRange,
  prefix: string,
  suffix: string,
  placeholder: string,
): FormatResult {
  const selected = value.slice(range.start, range.end);
  const inner = selected || placeholder;
  const next = value.slice(0, range.start) + prefix + inner + suffix + value.slice(range.end);
  const selectionStart = range.start + prefix.length;
  const selectionEnd = selectionStart + inner.length;
  return { value: next, selectionStart, selectionEnd };
}

function prefixLines(
  value: string,
  range: SelectionRange,
  prefixForLine: (lineIndex: number) => string,
  placeholder: string,
): FormatResult {
  const lineStart = value.lastIndexOf('\n', range.start - 1) + 1;
  const lineEndRaw = value.indexOf('\n', range.end);
  const lineEnd = lineEndRaw === -1 ? value.length : lineEndRaw;
  const block = value.slice(lineStart, lineEnd) || placeholder;
  const lines = block.split('\n');
  const prefixed = lines.map((line, i) => `${prefixForLine(i)}${line}`).join('\n');
  const next = value.slice(0, lineStart) + prefixed + value.slice(lineEnd);
  return {
    value: next,
    selectionStart: lineStart,
    selectionEnd: lineStart + prefixed.length,
  };
}

export function applyMarkdownFormat(
  value: string,
  range: SelectionRange,
  action: MarkdownAction,
): FormatResult {
  const safeStart = Math.max(0, Math.min(range.start, value.length));
  const safeEnd = Math.max(safeStart, Math.min(range.end, value.length));
  const safe: SelectionRange = { start: safeStart, end: safeEnd };

  switch (action) {
    case 'bold':
      return wrapInline(value, safe, '**', '**', 'texto en negrita');
    case 'italic':
      return wrapInline(value, safe, '*', '*', 'texto en cursiva');
    case 'link': {
      const selected = value.slice(safe.start, safe.end) || 'texto';
      const next = `${value.slice(0, safe.start)}[${selected}](url)${value.slice(safe.end)}`;
      const selectionStart = safe.start + 1;
      const selectionEnd = selectionStart + selected.length;
      return { value: next, selectionStart, selectionEnd };
    }
    case 'code': {
      const selected = value.slice(safe.start, safe.end);
      if (selected.includes('\n')) {
        const next = `${value.slice(0, safe.start)}\`\`\`\n${selected}\n\`\`\`${value.slice(safe.end)}`;
        const selectionStart = safe.start + 4;
        const selectionEnd = selectionStart + selected.length;
        return { value: next, selectionStart, selectionEnd };
      }
      return wrapInline(value, safe, '`', '`', 'código');
    }
    case 'h1':
      return prefixLines(value, safe, () => '# ', 'Encabezado 1');
    case 'h2':
      return prefixLines(value, safe, () => '## ', 'Encabezado 2');
    case 'h3':
      return prefixLines(value, safe, () => '### ', 'Encabezado 3');
    case 'quote':
      return prefixLines(value, safe, () => '> ', 'cita');
    case 'list':
      return prefixLines(value, safe, () => '- ', 'elemento');
    case 'image': {
      const selected = value.slice(safe.start, safe.end) || 'alt';
      const next = `${value.slice(0, safe.start)}![${selected}](url)${value.slice(safe.end)}`;
      const selectionStart = safe.start + 2;
      const selectionEnd = selectionStart + selected.length;
      return { value: next, selectionStart, selectionEnd };
    }
    default:
      return { value, selectionStart: safe.start, selectionEnd: safe.end };
  }
}

export function applyActionToTextarea(
  textarea: HTMLTextAreaElement | null,
  value: string,
  action: MarkdownAction,
  onChange: (next: string) => void,
): void {
  if (!textarea) return;
  const start = textarea.selectionStart ?? value.length;
  const end = textarea.selectionEnd ?? value.length;
  const result = applyMarkdownFormat(value, { start, end }, action);
  onChange(result.value);
  const restore = () => {
    try {
      textarea.focus();
      textarea.setSelectionRange(result.selectionStart, result.selectionEnd);
    } catch {
      // sin selección fiable
    }
  };
  if (typeof requestAnimationFrame === 'function') {
    requestAnimationFrame(() => {
      requestAnimationFrame(restore);
    });
  } else {
    setTimeout(restore, 0);
  }
}
