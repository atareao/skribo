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
  Skeleton,
  Space,
  Typography,
  Upload,
  message,
  theme,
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
import PageHeader from '../components/PageHeader.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import FormField from '../components/FormField.tsx';
import { deleteMedia, listMedia, updateMedia, uploadMedia } from '../api/client';
import { copyText } from '../utils/clipboard';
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

export interface MediaCardProps {
  item: MediaFile;
  onEdit: (item: MediaFile) => void;
  onDelete: (item: MediaFile) => Promise<void>;
  onCopy: (item: MediaFile) => Promise<void>;
}

const MediaCard = memo(function MediaCard({ item, onEdit, onDelete, onCopy }: MediaCardProps) {
  const { token } = theme.useToken();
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
        gap: token.marginXS,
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
  const { token } = theme.useToken();
  const isMobile = useIsMobile();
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
        // Una sola fuente de refresco: si era el último elemento de una
        // página no inicial, retroceder de página ya recarga la lista;
        // en el resto de casos, bump de reloadKey.
        if (items.length === 1 && pagination.offset > 0) {
          setPagination((prev) => ({
            limit: prev.limit,
            offset: Math.max(0, prev.offset - prev.limit),
          }));
        } else {
          refresh();
        }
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
    <div>
      <PageHeader
        title="Medios"
        description="Sube, consulta y gestiona los ficheros de la biblioteca."
      />

      <div style={{ marginBottom: token.marginLG }}>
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
        <Alert type="error" title={error} showIcon style={{ marginBottom: token.margin }} />
      ) : null}

      {loading ? (
        <div role="status" aria-label="Cargando medios" style={{ padding: `${token.margin}px 0` }}>
          <Skeleton active paragraph={{ rows: 6 }} />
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
        showQuickJumper={!isMobile}
        showSizeChanger={!isMobile}
        size={isMobile ? 'small' : undefined}
        style={{ marginTop: token.marginLG }}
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
          <Alert type="error" title={editError} showIcon style={{ marginBottom: token.margin }} />
        ) : null}
        <div>
          <FormField label="Texto alternativo" htmlFor="media-alt">
            <Input
              id="media-alt"
              aria-label="Texto alternativo"
              value={altText}
              onChange={(e) => setAltText(e.target.value)}
            />
          </FormField>
          <FormField label="Pie de foto" htmlFor="media-caption">
            <Input
              id="media-caption"
              aria-label="Pie de foto"
              value={caption}
              onChange={(e) => setCaption(e.target.value)}
            />
          </FormField>
        </div>
      </Modal>
    </div>
  );
}
