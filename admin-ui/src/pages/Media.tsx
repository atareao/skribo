import {
  Alert,
  Button,
  Card,
  Empty,
  Input,
  List,
  Modal,
  Pagination,
  Popconfirm,
  Space,
  Spin,
  Typography,
  Upload,
  message,
} from 'antd';
import type { UploadProps } from 'antd';
import {
  CopyOutlined,
  DeleteOutlined,
  EditOutlined,
  FileOutlined,
  InboxOutlined,
} from '@ant-design/icons';
import { memo, useCallback, useEffect, useState } from 'react';
import { deleteMedia, listMedia, updateMedia, uploadMedia } from '../api/client';
import type { MediaFile } from '../types/content';

const { Text } = Typography;

export interface MediaProps {
  /** Página inicial (1-based) para pruebas/integración. */
  initialPage?: number;
  pageSize?: number;
}

function errorMessage(err: unknown, fallback: string): string {
  const raw = err instanceof Error ? err.message : fallback;
  if (!raw) return fallback;
  try {
    const parsed = JSON.parse(raw) as { error?: unknown };
    if (parsed && typeof parsed.error === 'string' && parsed.error) return parsed.error;
  } catch {
    // no JSON
  }
  return raw;
}

function formatSize(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '—';
  if (bytes < 1024) return `${bytes} B`;
  const units = ['KB', 'MB', 'GB'];
  let value = bytes / 1024;
  let unit = 0;
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024;
    unit += 1;
  }
  return `${value.toFixed(1)} ${units[unit]}`;
}

function thumbnailUrl(item: MediaFile): string {
  if (item.variants.length === 0) return item.url;
  let smallest = item.variants[0]!;
  for (const variant of item.variants) {
    if (variant.width < smallest.width) smallest = variant;
  }
  return smallest.url || item.url;
}

async function copyText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // cae al fallback
  }
  try {
    const textarea = document.createElement('textarea');
    textarea.value = text;
    textarea.style.position = 'fixed';
    textarea.style.opacity = '0';
    document.body.appendChild(textarea);
    textarea.select();
    const ok = document.execCommand('copy');
    document.body.removeChild(textarea);
    return ok;
  } catch {
    return false;
  }
}

export interface MediaCardProps {
  item: MediaFile;
  onEdit: (item: MediaFile) => void;
  onDelete: (item: MediaFile) => Promise<void>;
  onCopy: (item: MediaFile) => Promise<void>;
}

const MediaCard = memo(function MediaCard({ item, onEdit, onDelete, onCopy }: MediaCardProps) {
  const isImage = item.mime_type.startsWith('image/');
  const dimensions =
    item.width !== null && item.height !== null ? `${item.width}×${item.height}` : null;

  const cover = isImage ? (
    <img
      src={thumbnailUrl(item)}
      alt={item.alt_text ?? item.original_name}
      loading="lazy"
      style={{ width: '100%', height: 160, objectFit: 'cover', display: 'block' }}
    />
  ) : (
    <div
      style={{
        height: 160,
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        gap: '0.5rem',
        background: '#fafafa',
        color: 'rgba(0, 0, 0, 0.45)',
      }}
    >
      <FileOutlined style={{ fontSize: 40 }} />
    </div>
  );

  return (
    <Card
      cover={cover}
      title={
        <span title={item.original_name} style={{ wordBreak: 'break-word' }}>
          {item.original_name}
        </span>
      }
      actions={[
        <Button
          key="edit"
          type="text"
          size="small"
          icon={<EditOutlined />}
          aria-label={`Editar ${item.original_name}`}
          onClick={() => onEdit(item)}
        >
          Editar
        </Button>,
        <Button
          key="copy"
          type="text"
          size="small"
          icon={<CopyOutlined />}
          aria-label={`Copiar URL de ${item.original_name}`}
          onClick={() => void onCopy(item)}
        >
          Copiar
        </Button>,
        <Popconfirm
          key="delete"
          title="¿Borrar este fichero?"
          description="Se eliminará el original y sus miniaturas. Esta acción no se puede deshacer."
          okText="Borrar"
          cancelText="Cancelar"
          okButtonProps={{ danger: true }}
          onConfirm={() => onDelete(item)}
        >
          <Button
            type="text"
            size="small"
            danger
            icon={<DeleteOutlined />}
            aria-label={`Borrar ${item.original_name}`}
          >
            Borrar
          </Button>
        </Popconfirm>,
      ]}
    >
      <Space orientation="vertical" size={2}>
        <Text type="secondary">
          {item.mime_type} · {formatSize(item.size_bytes)}
          {dimensions ? ` · ${dimensions}` : ''}
        </Text>
        {item.alt_text ? (
          <Text type="secondary" ellipsis>
            Alt: {item.alt_text}
          </Text>
        ) : null}
        {item.caption ? (
          <Text type="secondary" ellipsis>
            {item.caption}
          </Text>
        ) : null}
      </Space>
    </Card>
  );
});

export default function Media(props: MediaProps) {
  const pageSize = props.pageSize ?? 12;
  const [items, setItems] = useState<MediaFile[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [pagination, setPagination] = useState({
    limit: pageSize,
    offset: Math.max(0, (props.initialPage ?? 1) - 1) * pageSize,
  });
  const [total, setTotal] = useState(0);
  const [reloadKey, setReloadKey] = useState(0);

  const [editing, setEditing] = useState<MediaFile | null>(null);
  const [altText, setAltText] = useState('');
  const [caption, setCaption] = useState('');
  const [saving, setSaving] = useState(false);
  const [editError, setEditError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    async function fetchMedia() {
      setLoading(true);
      setError(null);
      try {
        const data = await listMedia({ limit: pagination.limit, offset: pagination.offset });
        if (cancelled) return;
        const list = data.items ?? [];
        setItems(list);
        setTotal(data.total ?? list.length);
        setPagination((prev) => ({
          limit: data.limit ?? prev.limit,
          offset: data.offset ?? prev.offset,
        }));
      } catch (err) {
        if (cancelled) return;
        if (err instanceof DOMException && err.name === 'AbortError') return;
        setError(errorMessage(err, 'Error al cargar los medios'));
      } finally {
        if (!cancelled) setLoading(false);
      }
    }
    void fetchMedia();
    return () => {
      cancelled = true;
    };
  }, [pagination.limit, pagination.offset, reloadKey]);

  const refresh = useCallback(() => setReloadKey((k) => k + 1), []);

  const refreshFirstPage = useCallback(() => {
    setPagination((prev) => (prev.offset === 0 ? prev : { ...prev, offset: 0 }));
    setReloadKey((k) => k + 1);
  }, []);

  const handleUpload = useCallback<NonNullable<UploadProps['customRequest']>>(
    async ({ file, onError, onProgress, onSuccess }) => {
      try {
        onProgress?.({ percent: 0 });
        const created = await uploadMedia(file as File);
        onSuccess?.(created);
        void message.success('Fichero subido correctamente');
        refreshFirstPage();
      } catch (err) {
        const msg = errorMessage(err, 'Error al subir el fichero');
        onError?.(err instanceof Error ? err : new Error(msg));
        void message.error(msg);
      }
    },
    [refreshFirstPage],
  );

  const handlePageChange = useCallback(
    (page: number, nextPageSize?: number) => {
      const size = nextPageSize ?? pagination.limit;
      setPagination({ limit: size, offset: (page - 1) * size });
    },
    [pagination.limit],
  );

  const currentPage =
    pagination.limit > 0 ? Math.floor(pagination.offset / pagination.limit) + 1 : 1;

  const handleEdit = useCallback((item: MediaFile) => {
    setEditing(item);
    setAltText(item.alt_text ?? '');
    setCaption(item.caption ?? '');
    setEditError(null);
  }, []);

  const handleDelete = useCallback(
    async (item: MediaFile) => {
      try {
        await deleteMedia(item.id);
        void message.success('Fichero borrado');
        if (items.length === 1 && pagination.offset > 0) {
          setPagination((prev) => ({
            limit: prev.limit,
            offset: Math.max(0, prev.offset - prev.limit),
          }));
        }
        refresh();
      } catch (err) {
        void message.error(errorMessage(err, 'Error al borrar el fichero'));
      }
    },
    [items.length, pagination.offset, refresh],
  );

  const handleCopy = useCallback(async (item: MediaFile) => {
    let absolute: string;
    try {
      absolute = new URL(item.url, window.location.origin).href;
    } catch {
      absolute = item.url;
    }
    const ok = await copyText(absolute);
    if (ok) {
      void message.success('URL copiada en el portapapeles');
    } else {
      void message.error(`No se pudo copiar la URL: ${absolute}`);
    }
  }, []);

  const handleSaveEdit = useCallback(async () => {
    if (!editing) return;
    setSaving(true);
    setEditError(null);
    try {
      const alt = altText.trim();
      const cap = caption.trim();
      await updateMedia(editing.id, {
        alt_text: alt ? alt : null,
        caption: cap ? cap : null,
      });
      void message.success('Metadatos actualizados');
      setEditing(null);
      refresh();
    } catch (err) {
      setEditError(errorMessage(err, 'Error al guardar los metadatos'));
    } finally {
      setSaving(false);
    }
  }, [altText, caption, editing, refresh]);

  return (
    <div style={{ padding: '2rem' }}>
      <div style={{ marginBottom: '1.5rem' }}>
        <h2>Medios</h2>
        <p>Sube, consulta y gestiona los ficheros de la biblioteca.</p>
      </div>

      <div style={{ marginBottom: '1.5rem' }}>
        <Upload.Dragger
          multiple
          customRequest={handleUpload}
          showUploadList={{ showRemoveIcon: false }}
        >
          <p className="ant-upload-drag-icon">
            <InboxOutlined />
          </p>
          <p className="ant-upload-text">Arrastra un fichero aquí o haz clic para subirlo</p>
          <p className="ant-upload-hint">
            Imágenes, audio y documentos permitidos por la configuración de medios.
          </p>
        </Upload.Dragger>
      </div>

      {error ? (
        <Alert type="error" title={error} showIcon style={{ marginBottom: '1rem' }} />
      ) : null}

      {loading ? (
        <div style={{ display: 'flex', justifyContent: 'center', padding: '3rem 0' }}>
          <Spin size="large" aria-label="Cargando medios" />
        </div>
      ) : (
        <List<MediaFile>
          grid={{ gutter: 16, xs: 1, sm: 2, md: 3, lg: 4, xl: 4, xxl: 6 }}
          dataSource={items}
          locale={{ emptyText: <Empty description="No hay ficheros en la biblioteca" /> }}
          renderItem={(item) => (
            <List.Item>
              <MediaCard item={item} onEdit={handleEdit} onDelete={handleDelete} onCopy={handleCopy} />
            </List.Item>
          )}
        />
      )}

      <Pagination
        current={currentPage}
        pageSize={pagination.limit}
        total={total}
        onChange={handlePageChange}
        showQuickJumper
        showSizeChanger
        style={{ marginTop: '1.5rem' }}
      />

      <Modal
        title="Editar metadatos"
        open={editing !== null}
        onOk={() => void handleSaveEdit()}
        onCancel={() => setEditing(null)}
        okText="Guardar"
        cancelText="Cancelar"
        confirmLoading={saving}
        destroyOnHidden
      >
        {editError ? (
          <Alert type="error" title={editError} showIcon style={{ marginBottom: '1rem' }} />
        ) : null}
        <Space orientation="vertical" style={{ width: '100%' }}>
          <label htmlFor="media-alt">Texto alternativo</label>
          <Input
            id="media-alt"
            aria-label="Texto alternativo"
            value={altText}
            onChange={(e) => setAltText(e.target.value)}
          />
          <label htmlFor="media-caption">Pie de foto</label>
          <Input
            id="media-caption"
            aria-label="Pie de foto"
            value={caption}
            onChange={(e) => setCaption(e.target.value)}
          />
        </Space>
      </Modal>
    </div>
  );
}
