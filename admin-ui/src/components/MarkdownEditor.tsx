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

const { Text } = Typography;
const { TextArea } = Input;

export interface MarkdownEditorProps {
  value: string;
  onChange: (next: string) => void;
  placeholder?: string;
}

function renderInline(text: string, keyPrefix: string) {
  const parts = text.split(/(\*\*[^*]+\*\*|`[^`]+`|\*[^*]+\*)/g).filter(Boolean);
  return parts.map((part, i) => {
    const key = `${keyPrefix}-${i}`;
    if (part.startsWith('**') && part.endsWith('**')) {
      return <strong key={key}>{part.slice(2, -2)}</strong>;
    }
    if (part.startsWith('`') && part.endsWith('`')) {
      return <code key={key}>{part.slice(1, -1)}</code>;
    }
    if (part.startsWith('*') && part.endsWith('*') && part.length > 2) {
      return <em key={key}>{part.slice(1, -1)}</em>;
    }
    return <span key={key}>{part}</span>;
  });
}

function MarkdownPreview({ markdown }: { markdown: string }) {
  const { token } = theme.useToken();
  const blocks = useMemo(() => {
    if (!markdown.trim()) return null;
    const result: React.ReactNode[] = [];
    const lines = markdown.split('\n');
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
  }, [markdown, token]);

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
export default function MarkdownEditor({ value, onChange, placeholder }: MarkdownEditorProps) {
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
              <MarkdownPreview markdown={value} />
            </div>
          ),
        },
      ]}
    />
  );
}