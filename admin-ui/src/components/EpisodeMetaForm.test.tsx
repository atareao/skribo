import { describe, expect, it, vi } from 'vitest';
import { useState } from 'react';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import EpisodeMetaForm from './EpisodeMetaForm';
import type { EpisodeMetaValue } from './EpisodeMetaForm';
import type { SeriesType } from '../types/content';

function lastMeta(spy: { mock: { calls: unknown[][] } }): EpisodeMetaValue {
  return spy.mock.calls[spy.mock.calls.length - 1]?.[0] as EpisodeMetaValue;
}

function Harness({
  seriesType,
  initial = {},
  onChange,
}: {
  seriesType: SeriesType;
  initial?: EpisodeMetaValue;
  onChange?: (meta: EpisodeMetaValue) => void;
}) {
  const [meta, setMeta] = useState<EpisodeMetaValue>(initial);
  return (
    <EpisodeMetaForm
      seriesType={seriesType}
      value={meta}
      onChange={(next) => {
        setMeta(next);
        onChange?.(next);
      }}
    />
  );
}

describe('EpisodeMetaForm', () => {
  it('en podcast muestra campos de audio y garantiza la forma mínima meta.audio', () => {
    const onChange = vi.fn();
    render(<Harness seriesType="podcast" onChange={onChange} />);

    expect(screen.getByLabelText('URL de audio')).toBeInTheDocument();
    expect(screen.queryByLabelText('URL de vídeo')).not.toBeInTheDocument();
    expect(screen.queryByLabelText('URL del repositorio')).not.toBeInTheDocument();

    expect(onChange).toHaveBeenCalled();
    const last = lastMeta(onChange);
    expect(last.audio).toEqual({ url: '' });
    expect(last.video).toBeNull();
  });

  it('al escribir la URL de audio emite audio actualizado y video null', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness seriesType="podcast" onChange={onChange} />);

    await user.type(screen.getByLabelText('URL de audio'), 'https://example.com/ep.mp3');

    const last = lastMeta(onChange);
    expect(last.audio?.url).toBe('https://example.com/ep.mp3');
    expect(last.video).toBeNull();
  });

  it('en show muestra campos de vídeo con plataforma por defecto youtube', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness seriesType="show" onChange={onChange} />);

    expect(screen.getByLabelText('URL de vídeo')).toBeInTheDocument();
    expect(screen.queryByLabelText('URL de audio')).not.toBeInTheDocument();

    await user.type(screen.getByLabelText('URL de vídeo'), 'https://youtu.be/abc');

    const last = lastMeta(onChange);
    expect(last.video).toMatchObject({ url: 'https://youtu.be/abc', platform: 'youtube' });
    expect(last.audio).toBeNull();
  });

  it('en post muestra campos de software sin audio ni vídeo', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness seriesType="post" onChange={onChange} />);

    expect(screen.queryByLabelText('URL de audio')).not.toBeInTheDocument();
    expect(screen.queryByLabelText('URL de vídeo')).not.toBeInTheDocument();

    await user.type(screen.getByLabelText('Licencia del software'), 'MIT');

    const last = lastMeta(onChange);
    expect(last.software?.license).toBe('MIT');
    expect(last.audio).toBeUndefined();
    expect(last.video).toBeUndefined();
  });

  it('normaliza espacios: el Gist vacío se guarda como null', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness seriesType="post" initial={{ gist_id: 'abc' }} onChange={onChange} />);

    const gist = screen.getByLabelText('ID de Gist');
    await user.clear(gist);
    await user.type(gist, '   ');

    const last = lastMeta(onChange);
    expect(last.gist_id).toBeNull();
  });

  it('muestra el TOC o el mensaje de ausencia', () => {
    const { unmount } = render(
      <Harness
        seriesType="post"
        initial={{ toc: [{ level: 1, title: 'Intro', id: 'intro' }, { level: 2, title: 'Detalle', id: 'detalle' }] }}
      />,
    );
    expect(screen.getByText('Intro')).toBeInTheDocument();
    expect(screen.getByText('#detalle')).toBeInTheDocument();
    unmount();

    render(<Harness seriesType="post" />);
    expect(screen.getByText('Sin tabla de contenidos generada.')).toBeInTheDocument();
  });

  it('valida JSON personalizado: avisa si es inválido y emite si es válido', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Harness seriesType="post" onChange={onChange} />);

    const jsonField = screen.getByLabelText('Datos personalizados en JSON');
    await user.type(jsonField, '{{');

    expect(
      await screen.findByText('JSON no válido. Corrígelo para que se guarde.'),
    ).toBeInTheDocument();
    // No debe haber emitido un custom inválido por el texto roto.
    const emittedCustoms = onChange.mock.calls.map(
      (call) => (call[0] as EpisodeMetaValue).custom,
    );
    expect(emittedCustoms.every((c) => c !== undefined && typeof c !== 'string')).toBe(true);

    await user.clear(jsonField);
    await user.type(jsonField, '{{"clave":"valor"}');

    expect(
      screen.queryByText('JSON no válido. Corrígelo para que se guarde.'),
    ).not.toBeInTheDocument();
    const last = lastMeta(onChange);
    expect(last.custom).toEqual({ clave: 'valor' });
  });
});
