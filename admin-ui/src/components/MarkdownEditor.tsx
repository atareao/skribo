import { Alert, Button, Input, Tabs, Tooltip, Typography, theme } from 'antd';
import type { TextAreaRef } from 'antd/es/input/TextArea';
import {
  BoldOutlined,
  ItalicOutlined,
  LinkOutlined,
  UnorderedListOutlined,
} from '@ant-design/icons';
import { useMemo, useRef, useState } from 'react';
import { applyActionToTextarea } from '../utils/markdownFormat';
import type { MarkdownAction } from '../utils/markdownFormat';
import { rewriteMarkdownTargets, siteOrigin } from '../utils/siteUrl';

const { Text } = Typography;
const { TextArea } = Input;

export interface MarkdownEditorProps {
  value: string;
  onChange: (next: string) => void;
  placeholder?: string;
  /**
   * URL del sitio (general.site_url): la vista previa reescribe a relativas
   * las URLs absolutas propias (p. ej. wp-content migrado de WordPress)
   * para que carguen desde la instancia actual. Solo afecta al render.
   */
  siteUrl?: string;
}

/**
 * Parsea `[texto](href)` o `![alt](src)` empezando en el corchete de apertura.
 * Cuenta profundidad de corchetes para soportar anidado (imagen dentro de
 * enlace, patrón migrado de WordPress). Devuelve null si la sintaxis no
 * cierra (se trata como texto literal).
 */
function parseLinkLike(text: string, start: number) {
  let depth = 1;
  let i = start + 1;
  while (i < text.length && depth > 0) {
    if (text[i] === '[') depth += 1;
    else if (text[i] === ']') depth -= 1;
    i += 1;
  }
  if (depth !== 0 || text[i] !== '(') return null;
  const close = text.indexOf(')', i + 1);
  if (close === -1) return null;
  return { inner: text.slice(start + 1, i - 1), target: text.slice(i + 1, close), end: close + 1 };
}

/** Solo permite http(s) y URLs relativas; bloquea javascript:, data:, etc. */
function safeUrl(raw: string): string | null {
  const url = raw.trim();
  if (!url) return null;
  if (url.startsWith('/')) return url;
  const scheme = url.match(/^([a-z][a-z0-9+.-]*):/i);
  if (!scheme) return url;
  return /^https?$/i.test(scheme[1]) ? url : null;
}

/** Separa la URL del título opcional: `src "Título"` → { url, title }. */
function splitUrlTitle(target: string): { url: string; title: string } {
  const [urlPart, ...rest] = target.trim().split(/\s+/);
  return { url: urlPart ?? '', title: rest.join(' ').replace(/^["']|["']$/g, '') };
}

function renderInline(text: string, keyPrefix: string): React.ReactNode[] {
  const nodes: React.ReactNode[] = [];
  let buffer = '';
  let i = 0;
  let k = 0;
  const flush = () => {
    if (buffer) {
      nodes.push(<span key={`${keyPrefix}-t${k++}`}>{buffer}</span>);
      buffer = '';
    }
  };
  while (i < text.length) {
    const ch = text[i];
    const parsed =
      (ch === '!' && text[i + 1] === '[' ? parseLinkLike(text, i + 1) : null) ??
      (ch === '[' ? parseLinkLike(text, i) : null);
    if (parsed) {
      const isImage = ch === '!';
      const { url, title } = splitUrlTitle(parsed.target);
      const safe = safeUrl(url);
      flush();
      const key = `${keyPrefix}-${k++}`;
      if (isImage) {
        nodes.push(
          safe === null ? (
            <span key={key}>{parsed.inner}</span>
          ) : (
            <img
              key={key}
              src={safe}
              alt={parsed.inner}
              title={title || undefined}
              style={{ maxWidth: '100%' }}
            />
          ),
        );
      } else if (safe === null) {
        // Enlace con esquema inseguro: se muestra el texto sin anchor.
        nodes.push(<span key={key}>{renderInline(parsed.inner, key)}</span>);
      } else {
        nodes.push(
          <a key={key} href={safe} target="_blank" rel="noopener noreferrer">
            {renderInline(parsed.inner, key)}
          </a>,
        );
      }
      i = parsed.end;
      continue;
    }
    if (ch === '*' && text[i + 1] === '*') {
      const end = text.indexOf('**', i + 2);
      if (end !== -1) {
        flush();
        nodes.push(
          <strong key={`${keyPrefix}-${k++}`}>{text.slice(i + 2, end)}</strong>,
        );
        i = end + 2;
        continue;
      }
    }
    if (ch === '`') {
      const end = text.indexOf('`', i + 1);
      if (end !== -1) {
        flush();
        nodes.push(<code key={`${keyPrefix}-${k++}`}>{text.slice(i + 1, end)}</code>);
        i = end + 1;
        continue;
      }
    }
    if (ch === '*') {
      const end = text.indexOf('*', i + 1);
      if (end !== -1 && end > i + 1) {
        flush();
        nodes.push(<em key={`${keyPrefix}-${k++}`}>{text.slice(i + 1, end)}</em>);
        i = end + 1;
        continue;
      }
    }
    buffer += ch;
    i += 1;
  }
  flush();
  return nodes;
}

function MarkdownPreview({ markdown, siteUrl }: { markdown: string; siteUrl?: string }) {
  const { token } = theme.useToken();
  const origin = useMemo(() => siteOrigin(siteUrl), [siteUrl]);
  const blocks = useMemo(() => {
    const effective = origin ? rewriteMarkdownTargets(markdown, origin) : markdown;
    if (!effective.trim()) return null;
    const result: React.ReactNode[] = [];
    const lines = effective.split('\n');
    let listItems: string[] = [];
    let codeLines: string[] | null = null;

    const flushList = () => {
      if (listItems.length === 0) return;
      const items = listItems;
      listItems = [];
      result.push(
        <ul key={`list-${result.length}`} style={{ paddingLeft: '1.25rem', margin: '0.25rem 0' }}>
          {items.map((item, i) => (
            <li key={i}>{renderInline(item, `li-${result.length}-${i}`)}</li>
          ))}
        </ul>,
      );
    };

    const flushCode = () => {
      if (codeLines === null) return;
      const code = codeLines.join('\n');
      codeLines = null;
      result.push(
        <pre
          key={`pre-${result.length}`}
          style={{
            background: token.colorFillTertiary,
            padding: '0.75rem',
            borderRadius: 6,
            overflowX: 'auto',
          }}
        >
          {code}
        </pre>,
      );
    };

    lines.forEach((line) => {
      if (line.startsWith('```')) {
        flushList();
        if (codeLines === null) {
          codeLines = [];
        } else {
          flushCode();
        }
        return;
      }
      if (codeLines !== null) {
        codeLines.push(line);
        return;
      }
      if (line.startsWith('### ')) {
        flushList();
        result.push(
          <h3 key={`h3-${result.length}`} style={{ margin: '0.5rem 0' }}>
            {renderInline(line.slice(4), `h3-${result.length}`)}
          </h3>,
        );
      } else if (line.startsWith('## ')) {
        flushList();
        result.push(
          <h2 key={`h2-${result.length}`} style={{ margin: '0.5rem 0' }}>
            {renderInline(line.slice(3), `h2-${result.length}`)}
          </h2>,
        );
      } else if (line.startsWith('# ')) {
        flushList();
        result.push(
          <h1 key={`h1-${result.length}`} style={{ margin: '0.5rem 0' }}>
            {renderInline(line.slice(2), `h1-${result.length}`)}
          </h1>,
        );
      } else if (line.startsWith('- ') || line.startsWith('* ')) {
        listItems.push(line.slice(2));
      } else if (line.trim() === '') {
        flushList();
      } else {
        flushList();
        result.push(
          <p key={`p-${result.length}`} style={{ margin: '0.25rem 0' }}>
            {renderInline(line, `p-${result.length}`)}
          </p>,
        );
      }
    });
    flushList();
    flushCode();
    return result;
  }, [markdown, token, origin]);

  if (!blocks) {
    return <Text type="secondary">La previsualización aparecerá aquí.</Text>;
  }
  return <div>{blocks}</div>;
}

interface ToolDef {
  key: MarkdownAction;
  label: string;
  icon: React.ReactNode;
}

const TOOLS: ToolDef[] = [
  { key: 'bold', label: 'Negrita', icon: <BoldOutlined /> },
  { key: 'italic', label: 'Cursiva', icon: <ItalicOutlined /> },
  { key: 'link', label: 'Enlace', icon: <LinkOutlined /> },
  { key: 'list', label: 'Lista', icon: <UnorderedListOutlined /> },
];

function getTextarea(ref: React.RefObject<TextAreaRef | null>): HTMLTextAreaElement | null {
  const current = ref.current;
  if (!current) return null;
  const inner = current.resizableTextArea?.textArea;
  if (inner) return inner;
  const native = current.nativeElement;
  if (native instanceof HTMLTextAreaElement) return native;
  return null;
}

/**
 * Editor Markdown con pestañas exclusivas «Editar» / «Vista previa»: o se ve la
 * edición (textarea controlada + toolbar) o la previsualización segura, nunca
 * ambas a la vez. Reutiliza `applyActionToTextarea` del proyecto (sin
 * dependencias nuevas).
 */
export default function MarkdownEditor({ value, onChange, placeholder, siteUrl }: MarkdownEditorProps) {
  const { token } = theme.useToken();
  const textareaRef = useRef<TextAreaRef | null>(null);
  const [activeKey, setActiveKey] = useState('edit');

  const run = (action: MarkdownAction) => {
    applyActionToTextarea(getTextarea(textareaRef), value, action, onChange);
  };

  return (
    <Tabs
      activeKey={activeKey}
      onChange={setActiveKey}
      items={[
        {
          key: 'edit',
          label: 'Editar',
          children: (
            <div>
              <div
                aria-label="Barra de herramientas Markdown"
                role="toolbar"
                style={{ display: 'flex', flexWrap: 'wrap', gap: 4, marginBottom: 8 }}
              >
                {TOOLS.map((tool) => (
                  <Tooltip key={tool.key} title={tool.label}>
                    <Button
                      size="small"
                      type="text"
                      aria-label={tool.label}
                      icon={tool.icon}
                      onMouseDown={(e) => {
                        // Evita perder la selección del textarea al pulsar el botón.
                        e.preventDefault();
                      }}
                      onClick={() => run(tool.key)}
                    />
                  </Tooltip>
                ))}
              </div>

              <TextArea
                ref={textareaRef}
                aria-label="Contenido en Markdown"
                value={value}
                onChange={(e) => onChange(e.target.value)}
                placeholder={placeholder ?? 'Escribe el contenido en Markdown...'}
                autoSize={{ minRows: 10, maxRows: 28 }}
              />
            </div>
          ),
        },
        {
          key: 'preview',
          label: 'Vista previa',
          children: !value.trim() ? (
            <Alert type="info" showIcon message="Escribe contenido para ver la previsualización." />
          ) : (
            <div
              style={{
                border: `1px solid ${token.colorBorderSecondary}`,
                borderRadius: 8,
                padding: '0.75rem 1rem',
                background: token.colorBgContainer,
                minWidth: 0,
                overflowWrap: 'anywhere',
              }}
            >
              <MarkdownPreview markdown={value} siteUrl={siteUrl} />
            </div>
          ),
        },
      ]}
    />
  );
}