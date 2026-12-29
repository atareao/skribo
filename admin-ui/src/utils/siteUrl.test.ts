import { describe, expect, it } from 'vitest';
import { rewriteMarkdownTargets, siteOrigin } from './siteUrl';

describe('siteOrigin', () => {
  it('extrae el origen ignorando path y barra final', () => {
    expect(siteOrigin('https://atareao.es/')).toBe('https://atareao.es');
    expect(siteOrigin('https://atareao.es/podcast/')).toBe('https://atareao.es');
    expect(siteOrigin('http://localhost:8081')).toBe('http://localhost:8081');
  });

  it('devuelve null sin siteUrl o con uno inválido', () => {
    expect(siteOrigin(undefined)).toBeNull();
    expect(siteOrigin('')).toBeNull();
    expect(siteOrigin('no-es-url')).toBeNull();
  });
});

describe('rewriteMarkdownTargets', () => {
  const origin = 'https://atareao.es';

  it('reescribe objetivos propios del sitio (imagen y enlace) a relativos', () => {
    const md =
      '[![Portada](https://atareao.es/wp-content/uploads/2018/01/foto.jpg "Título")](https://atareao.es/podcast/episodio/)';
    expect(rewriteMarkdownTargets(md, origin)).toBe(
      '[![Portada](/wp-content/uploads/2018/01/foto.jpg "Título")](/podcast/episodio/)',
    );
  });

  it('no toca URLs externas ni texto plano con la misma URL', () => {
    const md =
      'Ve [esto](https://example.com/a.jpg) y una mención https://atareao.es/wp-content/x.jpg';
    expect(rewriteMarkdownTargets(md, origin)).toBe(md);
  });

  it('no reescribe rutas que solo parecen el origen', () => {
    expect(rewriteMarkdownTargets('[x](https://atareao.es.evil.com/a)', origin)).toBe(
      '[x](https://atareao.es.evil.com/a)',
    );
  });
});