import { Alert, Input, InputNumber, Select, Space, Typography } from 'antd';
import { useEffect, useMemo, useState } from 'react';
import type { SeriesType } from '../types/content';

const { Text } = Typography;
const { TextArea } = Input;

/** Plataforma de vídeo soportada por el backend (`VideoPlatform`). */
export type VideoPlatform = 'youtube' | 'peertube' | 'direct';

/** Espejo de `AudioMeta` en `src/models/meta.rs`. */
export interface AudioMetaValue {
  url: string;
  duration?: number | null;
  guid?: string | null;
  size_bytes?: number | null;
  mime?: string | null;
}

/** Espejo de `VideoMeta` en `src/models/meta.rs`. */
export interface VideoMetaValue {
  url: string;
  platform: VideoPlatform;
  embed_id?: string | null;
  duration?: number | null;
}

/** Espejo de `SoftwareMeta` en `src/models/meta.rs`. */
export interface SoftwareMetaValue {
  repo_url?: string | null;
  license?: string | null;
  category?: string | null;
  stars?: number | null;
  language?: string | null;
}

/** Espejo de `TocEntry` en `src/models/meta.rs`. */
export interface TocEntryValue {
  level: number;
  title: string;
  id: string;
}

/**
 * Espejo de `EpisodeMeta` en `src/models/meta.rs`.
 * Esta es la forma que el backend deserializa/valida.
 */
export interface EpisodeMetaValue {
  audio?: AudioMetaValue | null;
  video?: VideoMetaValue | null;
  software?: SoftwareMetaValue | null;
  gist_id?: string | null;
  toc?: TocEntryValue[];
  custom?: unknown;
}

export interface EpisodeMetaFormProps {
  seriesType: SeriesType | string;
  value: EpisodeMetaValue | null | undefined;
  onChange: (meta: EpisodeMetaValue) => void;
}

function asMeta(value: EpisodeMetaValue | null | undefined): EpisodeMetaValue {
  return value ?? {};
}

function nonEmpty(value: string | null | undefined): string | null {
  if (value === undefined || value === null) return null;
  const trimmed = value.trim();
  return trimmed === '' ? null : trimmed;
}

const PLATFORM_OPTIONS: { label: string; value: VideoPlatform }[] = [
  { label: 'YouTube', value: 'youtube' },
  { label: 'PeerTube', value: 'peertube' },
  { label: 'Directo', value: 'direct' },
];

function AudioMetaFields({
  value,
  onChange,
}: {
  value: AudioMetaValue | null | undefined;
  onChange: (next: AudioMetaValue) => void;
}) {
  const audio: AudioMetaValue = value ?? { url: '' };
  return (
    <Space direction="vertical" size="middle" style={{ display: 'flex', width: '100%' }}>
      <div>
        <Text strong>
          URL de audio <Text type="danger">*</Text>
        </Text>
        <Input
          aria-label="URL de audio"
          placeholder="https://ejemplo.com/episodio.mp3"
          value={audio.url}
          onChange={(e) => onChange({ ...audio, url: e.target.value })}
          style={{ marginTop: 4 }}
        />
        <Text type="secondary" style={{ fontSize: 12 }}>
          Obligatorio para series de tipo podcast.
        </Text>
      </div>
      <div>
        <Text strong>Duración (segundos)</Text>
        <InputNumber
          aria-label="Duración del audio en segundos"
          min={0}
          style={{ width: '100%', marginTop: 4 }}
          placeholder="Ej. 3600"
          value={audio.duration ?? null}
          onChange={(n) => onChange({ ...audio, duration: typeof n === 'number' ? n : null })}
        />
      </div>
      <div>
        <Text strong>GUID</Text>
        <Input
          aria-label="GUID de audio"
          placeholder="Identificador único del episodio (opcional)"
          value={audio.guid ?? ''}
          onChange={(e) => onChange({ ...audio, guid: nonEmpty(e.target.value) })}
          style={{ marginTop: 4 }}
        />
      </div>
      <div>
        <Text strong>Tipo MIME</Text>
        <Input
          aria-label="Tipo MIME de audio"
          placeholder="audio/mpeg"
          value={audio.mime ?? ''}
          onChange={(e) => onChange({ ...audio, mime: nonEmpty(e.target.value) })}
          style={{ marginTop: 4 }}
        />
      </div>
      <div>
        <Text strong>Tamaño (bytes)</Text>
        <InputNumber
          aria-label="Tamaño del audio en bytes"
          min={0}
          style={{ width: '100%', marginTop: 4 }}
          placeholder="Ej. 12345678"
          value={audio.size_bytes ?? null}
          onChange={(n) =>
            onChange({ ...audio, size_bytes: typeof n === 'number' ? n : null })
          }
        />
      </div>
    </Space>
  );
}

function VideoMetaFields({
  value,
  onChange,
}: {
  value: VideoMetaValue | null | undefined;
  onChange: (next: VideoMetaValue) => void;
}) {
  const video: VideoMetaValue = value ?? { url: '', platform: 'youtube' };
  return (
    <Space direction="vertical" size="middle" style={{ display: 'flex', width: '100%' }}>
      <div>
        <Text strong>
          URL de vídeo <Text type="danger">*</Text>
        </Text>
        <Input
          aria-label="URL de vídeo"
          placeholder="https://www.youtube.com/watch?v=..."
          value={video.url}
          onChange={(e) => onChange({ ...video, url: e.target.value })}
          style={{ marginTop: 4 }}
        />
        <Text type="secondary" style={{ fontSize: 12 }}>
          Obligatorio para series de tipo vídeo.
        </Text>
      </div>
      <div>
        <Text strong>Plataforma</Text>
        <Select<VideoPlatform>
          aria-label="Plataforma de vídeo"
          style={{ width: '100%', marginTop: 4 }}
          value={video.platform}
          options={PLATFORM_OPTIONS}
          onChange={(platform) => onChange({ ...video, platform })}
        />
      </div>
      <div>
        <Text strong>ID de incrustación (embed)</Text>
        <Input
          aria-label="ID de incrustación de vídeo"
          placeholder="dQw4w9WgXcQ"
          value={video.embed_id ?? ''}
          onChange={(e) => onChange({ ...video, embed_id: nonEmpty(e.target.value) })}
          style={{ marginTop: 4 }}
        />
      </div>
      <div>
        <Text strong>Duración (segundos)</Text>
        <InputNumber
          aria-label="Duración del vídeo en segundos"
          min={0}
          style={{ width: '100%', marginTop: 4 }}
          placeholder="Ej. 600"
          value={video.duration ?? null}
          onChange={(n) => onChange({ ...video, duration: typeof n === 'number' ? n : null })}
        />
      </div>
    </Space>
  );
}

function SoftwareMetaFields({
  value,
  onChange,
}: {
  value: SoftwareMetaValue | null | undefined;
  onChange: (next: SoftwareMetaValue) => void;
}) {
  const software: SoftwareMetaValue = value ?? {};
  return (
    <Space direction="vertical" size="middle" style={{ display: 'flex', width: '100%' }}>
      <div>
        <Text strong>URL del repositorio</Text>
        <Input
          aria-label="URL del repositorio"
          placeholder="https://github.com/usuario/proyecto"
          value={software.repo_url ?? ''}
          onChange={(e) => onChange({ ...software, repo_url: nonEmpty(e.target.value) })}
          style={{ marginTop: 4 }}
        />
      </div>
      <div>
        <Text strong>Licencia</Text>
        <Input
          aria-label="Licencia del software"
          placeholder="MIT"
          value={software.license ?? ''}
          onChange={(e) => onChange({ ...software, license: nonEmpty(e.target.value) })}
          style={{ marginTop: 4 }}
        />
      </div>
      <div>
        <Text strong>Categoría</Text>
        <Input
          aria-label="Categoría del software"
          placeholder="CLI, librería, servicio..."
          value={software.category ?? ''}
          onChange={(e) => onChange({ ...software, category: nonEmpty(e.target.value) })}
          style={{ marginTop: 4 }}
        />
      </div>
      <div>
        <Text strong>Lenguaje</Text>
        <Input
          aria-label="Lenguaje del software"
          placeholder="Rust"
          value={software.language ?? ''}
          onChange={(e) => onChange({ ...software, language: nonEmpty(e.target.value) })}
          style={{ marginTop: 4 }}
        />
      </div>
      <div>
        <Text strong>Estrellas</Text>
        <InputNumber
          aria-label="Estrellas del repositorio"
          min={0}
          style={{ width: '100%', marginTop: 4 }}
          placeholder="0"
          value={software.stars ?? null}
          onChange={(n) => onChange({ ...software, stars: typeof n === 'number' ? n : null })}
        />
      </div>
    </Space>
  );
}

function TocDisplay({ toc }: { toc: TocEntryValue[] | undefined }) {
  if (!toc || toc.length === 0) {
    return <Text type="secondary">Sin tabla de contenidos generada.</Text>;
  }
  return (
    <ul style={{ margin: 0, paddingLeft: '1.25rem' }}>
      {toc.map((entry, idx) => (
        <li key={`${entry.id}-${idx}`} style={{ marginLeft: (entry.level - 1) * 12 }}>
          <Text>
            {entry.title} <Text type="secondary">#{entry.id}</Text>
          </Text>
        </li>
      ))}
    </ul>
  );
}

function serializeCustom(value: unknown): string {
  if (value === undefined || value === null) return '';
  if (typeof value === 'object' && !Array.isArray(value) && Object.keys(value as object).length === 0) {
    return '';
  }
  try {
    return JSON.stringify(value, null, 2);
  } catch {
    return '';
  }
}

function CustomJsonField({
  value,
  onChange,
}: {
  value: unknown;
  onChange: (next: unknown) => void;
}) {
  const external = useMemo(() => serializeCustom(value), [value]);
  const [text, setText] = useState(external);
  const [error, setError] = useState<string | null>(null);
  const [lastExternal, setLastExternal] = useState(external);

  // Sincroniza cuando el valor externo cambia (p.ej. carga de episodio),
  // pero no pisa mientras el usuario tiene un JSON inválido en edición.
  useEffect(() => {
    if (external !== lastExternal) {
      setLastExternal(external);
      if (!error) {
        setText(external);
      }
    }
  }, [external, lastExternal, error]);

  return (
    <div>
      <Text strong>Datos personalizados (JSON)</Text>
      <TextArea
        aria-label="Datos personalizados en JSON"
        rows={4}
        style={{ marginTop: 4, fontFamily: 'monospace' }}
        placeholder={'{\n  "clave": "valor"\n}'}
        value={text}
        onChange={(e) => {
          const nextText = e.target.value;
          setText(nextText);
          if (nextText.trim() === '') {
            setError(null);
            onChange({});
            return;
          }
          try {
            const parsed: unknown = JSON.parse(nextText);
            setError(null);
            onChange(parsed);
          } catch {
            setError('JSON no válido. Corrígelo para que se guarde.');
          }
        }}
      />
      {error ? <Alert type="warning" showIcon style={{ marginTop: 8 }} message={error} /> : null}
    </div>
  );
}

/**
 * Formulario dinámico de metadatos de episodio según el tipo de serie.
 * Emite la forma que valida el backend:
 * - podcast => `meta.audio` no nulo (con `url`)
 * - show    => `meta.video` no nulo (con `url` y `platform`)
 * - post    => metadatos genéricos opcionales (software/gist/toc/custom)
 */
export default function EpisodeMetaForm({ seriesType, value, onChange }: EpisodeMetaFormProps) {
  const meta = asMeta(value);

  const update = (patch: Partial<EpisodeMetaValue>) => {
    onChange({ ...meta, ...patch });
  };

  const showAudio = seriesType === 'podcast';
  const showVideo = seriesType === 'show';
  const showSoftware = seriesType === 'post';

  // Garantiza la forma mínima que valida el backend cuando el tipo lo exige.
  useEffect(() => {
    if (showAudio && (meta.audio === undefined || meta.audio === null)) {
      onChange({ ...meta, audio: { url: '' }, video: null });
    } else if (showVideo && (meta.video === undefined || meta.video === null)) {
      onChange({ ...meta, video: { url: '', platform: 'youtube' }, audio: null });
    }
  }, [showAudio, showVideo, meta, onChange]);

  return (
    <Space direction="vertical" size="large" style={{ display: 'flex', width: '100%' }}>
      {showAudio ? (
        <section>
          <Text strong style={{ display: 'block', marginBottom: 8, fontSize: 15 }}>
            Audio
          </Text>
          <AudioMetaFields
            value={meta.audio}
            onChange={(audio) => update({ audio, video: null })}
          />
        </section>
      ) : null}

      {showVideo ? (
        <section>
          <Text strong style={{ display: 'block', marginBottom: 8, fontSize: 15 }}>
            Vídeo
          </Text>
          <VideoMetaFields
            value={meta.video}
            onChange={(video) => update({ video, audio: null })}
          />
        </section>
      ) : null}

      {showSoftware ? (
        <section>
          <Text strong style={{ display: 'block', marginBottom: 8, fontSize: 15 }}>
            Software
          </Text>
          <SoftwareMetaFields
            value={meta.software}
            onChange={(software) => update({ software })}
          />
        </section>
      ) : null}

      <section>
        <Text strong style={{ display: 'block', marginBottom: 8, fontSize: 15 }}>
          Metadatos generales
        </Text>
        <Space direction="vertical" size="middle" style={{ display: 'flex', width: '100%' }}>
          <div>
            <Text strong>ID de Gist</Text>
            <Input
              aria-label="ID de Gist"
              placeholder="abc123def456"
              value={meta.gist_id ?? ''}
              onChange={(e) => update({ gist_id: nonEmpty(e.target.value) })}
              style={{ marginTop: 4 }}
            />
          </div>
          <div>
            <Text strong style={{ display: 'block', marginBottom: 4 }}>
              Tabla de contenidos (TOC)
            </Text>
            <TocDisplay toc={meta.toc} />
          </div>
          <CustomJsonField value={meta.custom} onChange={(custom) => update({ custom })} />
        </Space>
      </section>
    </Space>
  );
}
