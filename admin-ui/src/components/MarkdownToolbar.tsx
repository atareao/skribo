import { Button, Tooltip } from 'antd';
import type { TextAreaRef } from 'antd/es/input/TextArea';
import {
  BoldOutlined,
  ItalicOutlined,
  LinkOutlined,
  UnorderedListOutlined,
} from '@ant-design/icons';
import { applyActionToTextarea } from '../utils/markdownFormat';
import type { MarkdownAction } from '../utils/markdownFormat';

export interface MarkdownToolbarProps {
  textareaRef: React.RefObject<TextAreaRef | null>;
  value: string;
  onChange: (next: string) => void;
  onInsertImage: () => void;
}

interface ToolDef {
  key: string;
  label: string;
  action?: MarkdownAction;
  text?: string;
  onClick?: () => void;
}

function getTextarea(ref: React.RefObject<TextAreaRef | null>): HTMLTextAreaElement | null {
  const current = ref.current;
  if (!current) return null;
  const inner = current.resizableTextArea?.textArea;
  if (inner) return inner;
  const native = current.nativeElement;
  if (native instanceof HTMLTextAreaElement) return native;
  return null;
}

export default function MarkdownToolbar({
  textareaRef,
  value,
  onChange,
  onInsertImage,
}: MarkdownToolbarProps) {
  const run = (action: MarkdownAction) => {
    applyActionToTextarea(getTextarea(textareaRef), value, action, onChange);
  };

  const tools: ToolDef[] = [
    { key: 'h1', label: 'Encabezado 1', text: 'H1', action: 'h1' },
    { key: 'h2', label: 'Encabezado 2', text: 'H2', action: 'h2' },
    { key: 'h3', label: 'Encabezado 3', text: 'H3', action: 'h3' },
    { key: 'bold', label: 'Negrita', action: 'bold' },
    { key: 'italic', label: 'Cursiva', action: 'italic' },
    { key: 'link', label: 'Enlace', action: 'link' },
    { key: 'list', label: 'Lista', action: 'list' },
    { key: 'quote', label: 'Cita', text: '“', action: 'quote' },
    { key: 'code', label: 'Código', text: '</>', action: 'code' },
    { key: 'image', label: 'Imagen', text: '🖼', onClick: onInsertImage },
  ];

  const iconFor = (key: string) => {
    switch (key) {
      case 'bold':
        return <BoldOutlined />;
      case 'italic':
        return <ItalicOutlined />;
      case 'link':
        return <LinkOutlined />;
      case 'list':
        return <UnorderedListOutlined />;
      default:
        return undefined;
    }
  };

  return (
    <div
      aria-label="Barra de herramientas Markdown"
      role="toolbar"
      style={{ display: 'flex', flexWrap: 'wrap', gap: '0.25rem', marginBottom: '0.5rem' }}
    >
      {tools.map((tool) => {
        const icon = iconFor(tool.key);
        return (
          <Tooltip key={tool.key} title={tool.label}>
            <Button
              size="small"
              type="text"
              aria-label={tool.label}
              icon={icon}
              onMouseDown={(e) => {
                // Evita perder la selección del textarea al pulsar el botón.
                e.preventDefault();
              }}
              onClick={() => {
                if (tool.onClick) {
                  tool.onClick();
                  return;
                }
                if (tool.action) run(tool.action);
              }}
            >
              {icon ? null : tool.text}
            </Button>
          </Tooltip>
        );
      })}
    </div>
  );
}
