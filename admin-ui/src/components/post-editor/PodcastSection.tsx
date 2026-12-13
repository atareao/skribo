import { Input, InputNumber, Switch, theme } from 'antd';
import FormField from '../FormField';

export interface PodcastSectionProps {
  audioUrl: string;
  audioType: string;
  durationSeconds: number | undefined;
  episodeNumber: number | undefined;
  seasonNumber: number | undefined;
  episodeType: string;
  explicit: boolean;
  guid: string;
  audioUrlError: string | null;
  onAudioUrlChange: (value: string) => void;
  onAudioTypeChange: (value: string) => void;
  onDurationSecondsChange: (value: number | undefined) => void;
  onEpisodeNumberChange: (value: number | undefined) => void;
  onSeasonNumberChange: (value: number | undefined) => void;
  onEpisodeTypeChange: (value: string) => void;
  onExplicitChange: (checked: boolean) => void;
  onGuidChange: (value: string) => void;
}

export default function PodcastSection({
  audioUrl,
  audioType,
  durationSeconds,
  episodeNumber,
  seasonNumber,
  episodeType,
  explicit,
  guid,
  audioUrlError,
  onAudioUrlChange,
  onAudioTypeChange,
  onDurationSecondsChange,
  onEpisodeNumberChange,
  onSeasonNumberChange,
  onEpisodeTypeChange,
  onExplicitChange,
  onGuidChange,
}: PodcastSectionProps) {
  const { token } = theme.useToken();

  return (
    <section style={{ marginBottom: token.margin }}>
      <h3>Metadatos de podcast</h3>

      <FormField label="URL de audio" htmlFor="podcast-audio-url">
        <Input
          id="podcast-audio-url"
          value={audioUrl}
          onChange={(e) => onAudioUrlChange(e.target.value)}
          status={audioUrlError ? 'error' : undefined}
          aria-invalid={audioUrlError ? true : undefined}
          aria-describedby={audioUrlError ? 'podcast-audio-url-error' : undefined}
          placeholder="https://…/episodio.mp3"
        />
        {audioUrlError ? (
          <div id="podcast-audio-url-error" style={{ color: token.colorError }}>
            {audioUrlError}
          </div>
        ) : null}
      </FormField>

      <FormField label="Tipo de audio" htmlFor="podcast-audio-type">
        <Input
          id="podcast-audio-type"
          value={audioType}
          onChange={(e) => onAudioTypeChange(e.target.value)}
          placeholder="audio/mpeg"
        />
      </FormField>

      <FormField label="Duración (segundos)" htmlFor="podcast-duration">
        <InputNumber
          id="podcast-duration"
          value={durationSeconds}
          onChange={(value) => onDurationSecondsChange(value ?? undefined)}
          min={0}
          style={{ width: '100%' }}
        />
      </FormField>

      <FormField label="Número de episodio" htmlFor="podcast-episode-number">
        <InputNumber
          id="podcast-episode-number"
          value={episodeNumber}
          onChange={(value) => onEpisodeNumberChange(value ?? undefined)}
          min={0}
          style={{ width: '100%' }}
        />
      </FormField>

      <FormField label="Número de temporada" htmlFor="podcast-season-number">
        <InputNumber
          id="podcast-season-number"
          value={seasonNumber}
          onChange={(value) => onSeasonNumberChange(value ?? undefined)}
          min={0}
          style={{ width: '100%' }}
        />
      </FormField>

      <FormField label="Tipo de episodio" htmlFor="podcast-episode-type">
        <Input
          id="podcast-episode-type"
          value={episodeType}
          onChange={(e) => onEpisodeTypeChange(e.target.value)}
          placeholder="full, trailer, bonus…"
        />
      </FormField>

      <FormField label="Explícito" htmlFor="podcast-explicit">
        <div>
          <Switch
            id="podcast-explicit"
            aria-label="Explícito"
            checked={explicit}
            onChange={(checked) => onExplicitChange(checked)}
          />
        </div>
      </FormField>

      <FormField label="GUID" htmlFor="podcast-guid">
        <Input
          id="podcast-guid"
          value={guid}
          onChange={(e) => onGuidChange(e.target.value)}
          placeholder="Identificador estable (opcional)"
        />
      </FormField>
    </section>
  );
}
