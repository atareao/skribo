import { Alert, Button, Drawer, Empty, List, Modal, Pagination, Space, Spin, Typography, Upload, message } from 'antd';
import type { UploadProps } from 'antd';
import { FileOutlined, InboxOutlined } from '@ant-design/icons';
import { memo, useCallback, useEffect, useState } from 'react';
import { listMedia, uploadMedia } from '../api/client';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { copyText } from '../utils/clipboard';
import type { MediaFile } from '../types/content';

const { Text } = Typography;

export interface MediaPickerProps {
  open: boolean;
  onCancel: () => void;
  onSelect: (media: MediaFile) => void;
  pageSize?: number;
  title?: string;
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

function thumbnailUrl(item: MediaFile): string {
  if (item.variants.length === 0) return item.url;
  let smallest = item.variants[0]!;
  for (const variant of item.variants) {
    if (variant.width < smallest.width) smallest = variant;
  }
  return smallest.url || item.url;
}

interface PickerCardProps {
  item: MediaFile;
  onSelect: (media: MediaFile) => void;
}

const PickerCard = memo(function PickerCard({ item, onSelect }: PickerCardProps) {
  const isImage = item.mime_type.startsWith('image/');

  const handleCopy = useCallback(async () => {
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
  }, [item.url]);
  return (
    <div
      style={{
        border: '1px solid #f0f0f0',
        borderRadius: 8,
        overflow: 'hidden',
        background: '#fff',
        display: 'flex',
        flexDirection: 'column',
        height: '100%',
      }}
    >
      {isImage ? (
        <img
          src={thumbnailUrl(item)}
          alt={item.alt_text ?? item.original_name}
          loading="lazy"
          style={{ width: '100%', height: 120, objectFit: 'cover', display: 'block' }}
        />
      ) : (
        <div
          style={{
            height: 120,
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            background: '#fafafa',
            color: 'rgba(0,0,0,0.45)',
          }}
        >
          <FileOutlined style={{ fontSize: 32 }} />
        </div>
      )}
      <div style={{ padding: '0.5rem', display: 'flex', flexDirection: 'column', gap: '0.5rem', flex: 1 }}>
        <Text ellipsis title={item.original_name} style={{ display: 'block' }}>
          {item.original_name}
        </Text>
        <Button
          size="small"
          type="primary"
          aria-label={`Seleccionar ${item.original_name}`}
          onClick={() => onSelect(item)}
        >
          Seleccionar
        </Button>
        <Button
          size="small"
          aria-label={`Copiar URL de ${item.original_name}`}
          onClick={() => {
            void handleCopy();
          }}
        >
          Copiar URL
        </Button>
      </div>
    </div>
  );
});

export default function MediaPicker({
  open,
  onCancel,
  onSelect,
  pageSize = 8,
  title = 'Seleccionar medio',
}: MediaPickerProps) {
  const isMobile = useIsMobile();
  const [items, setItems] = useState<MediaFile[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [page, setPage] = useState(1);
  const [total, setTotal] = useState(0);
  const [reloadKey, setReloadKey] = useState(0);

  // Al abrir, normaliza a la primera página durante el render (patrón
  // recomendado por React): el único efecto de carga de abajo se dispara
  // una sola vez por apertura, sin fetch duplicado.
  const [prevOpen, setPrevOpen] = useState(open);
  if (open && !prevOpen) {
    setPrevOpen(true);
    if (page !== 1) setPage(1);
  } else if (!open && prevOpen) {
    setPrevOpen(false);
  }

  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    async function load() {
      setLoading(true);
      setError(null);
      try {
        const data = await listMedia({ limit: pageSize, offset: (page - 1) * pageSize });
        if (cancelled) return;
        setItems(data.items ?? []);
        setTotal(data.total ?? 0);
      } catch (err) {
        if (cancelled) return;
        setError(errorMessage(err, 'Error al cargar los medios'));
      } finally {
        if (!cancelled) setLoading(false);
      }
    }
    void load();
    return () => {
      cancelled = true;
    };
  }, [open, page, pageSize, reloadKey]);

  const handleUpload = useCallback<NonNullable<UploadProps['customRequest']>>(
    async ({ file, onError, onProgress, onSuccess }) => {
      try {
        onProgress?.({ percent: 0 });
        const created = await uploadMedia(file as File);
        onSuccess?.(created);
        void message.success('Fichero subido correctamente');
        setPage(1);
        setReloadKey((k) => k + 1);
      } catch (err) {
        const msg = errorMessage(err, 'Error al subir el fichero');
        onError?.(err instanceof Error ? err : new Error(msg));
        void message.error(msg);
      }
    },
    [],
  );

  const content = (
    <Space orientation="vertical" style={{ width: '100%' }} size="middle">
      <Upload.Dragger
        multiple
        customRequest={handleUpload}
        showUploadList={{ showRemoveIcon: false }}
      >
        <p className="ant-upload-drag-icon">
          <InboxOutlined />
        </p>
        <p className="ant-upload-text">Arrastra un fichero aquí o haz clic para subirlo</p>
      </Upload.Dragger>

      {error ? <Alert type="error" title={error} showIcon /> : null}

      {loading ? (
        <div style={{ display: 'flex', justifyContent: 'center', padding: '2rem 0' }}>
          <Spin aria-label="Cargando medios" />
        </div>
      ) : (
        <List<MediaFile>
          grid={{ gutter: 12, xs: 1, sm: 2, md: 3, lg: 4 }}
          dataSource={items}
          locale={{ emptyText: <Empty description="No hay ficheros en la biblioteca" /> }}
          renderItem={(item) => (
            <List.Item>
              <PickerCard item={item} onSelect={onSelect} />
            </List.Item>
          )}
        />
      )}

      <Pagination
        current={page}
        pageSize={pageSize}
        total={total}
        onChange={(p) => setPage(p)}
        size="small"
        showSizeChanger={false}
      />
    </Space>
  );

  if (isMobile) {
    return (
      <Drawer
        title={title}
        open={open}
        onClose={onCancel}
        placement="right"
        width="100%"
        styles={{ body: { display: 'flex', flexDirection: 'column' } }}
      >
        {content}
      </Drawer>
    );
  }

  return (
    <Modal
      title={title}
      open={open}
      onCancel={onCancel}
      footer={null}
      width={900}
      destroyOnHidden
    >
      {content}
    </Modal>
  );
}
