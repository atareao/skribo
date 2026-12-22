import { Radio } from 'antd';
import type { SeriesType } from '../types/content';

export type SeriesKind = Extract<SeriesType, 'post' | 'podcast' | 'show'>;

export interface SeriesTypeSelectorProps {
  value: SeriesKind;
  onChange: (type: SeriesKind) => void;
  disabled?: boolean;
}

const OPTIONS: { label: string; value: SeriesKind }[] = [
  { label: 'Artículos', value: 'post' },
  { label: 'Podcast', value: 'podcast' },
  { label: 'Vídeo', value: 'show' },
];

/**
 * Selector del tipo de serie. Al cambiar, el padre decide qué campos de
 * metadatos mostrar (este componente solo emite el tipo).
 */
export default function SeriesTypeSelector({
  value,
  onChange,
  disabled = false,
}: SeriesTypeSelectorProps) {
  return (
    <Radio.Group
      optionType="button"
      buttonStyle="solid"
      value={value}
      disabled={disabled}
      onChange={(e) => onChange(e.target.value as SeriesKind)}
      options={OPTIONS}
      aria-label="Tipo de serie"
    />
  );
}
