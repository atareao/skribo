import { Button, Input, Switch, theme } from 'antd';
import FormField from '../FormField';

export interface SeoSectionProps {
  metaTitle: string;
  metaDescription: string;
  canonicalUrl: string;
  ogTitle: string;
  ogDescription: string;
  ogImageId: string | null;
  ogPreviewUrl: string | null;
  hasFeaturedImage: boolean;
  robotsNoindex: boolean;
  focusKeyword: string;
  onMetaTitleChange: (value: string) => void;
  onMetaDescriptionChange: (value: string) => void;
  onCanonicalUrlChange: (value: string) => void;
  onOgTitleChange: (value: string) => void;
  onOgDescriptionChange: (value: string) => void;
  onOpenOgPicker: () => void;
  onRemoveOgImage: () => void;
  onRobotsNoindexChange: (checked: boolean) => void;
  onFocusKeywordChange: (value: string) => void;
}

export default function SeoSection({
  metaTitle,
  metaDescription,
  canonicalUrl,
  ogTitle,
  ogDescription,
  ogImageId,
  ogPreviewUrl,
  hasFeaturedImage,
  robotsNoindex,
  focusKeyword,
  onMetaTitleChange,
  onMetaDescriptionChange,
  onCanonicalUrlChange,
  onOgTitleChange,
  onOgDescriptionChange,
  onOpenOgPicker,
  onRemoveOgImage,
  onRobotsNoindexChange,
  onFocusKeywordChange,
}: SeoSectionProps) {
  const { token } = theme.useToken();

  return (
    <section style={{ marginBottom: token.margin }}>
      <h3>SEO</h3>

      <FormField
        label="Meta título"
        htmlFor="post-meta-title"
        extra={
          <div
            style={{
              color: metaTitle.length > 60 ? token.colorWarning : token.colorTextSecondary,
            }}
          >
            {metaTitle.length}/60 caracteres (guía ~60)
          </div>
        }
      >
        <Input
          id="post-meta-title"
          value={metaTitle}
          onChange={(e) => onMetaTitleChange(e.target.value)}
          placeholder="Meta título (opcional)"
        />
      </FormField>

      <FormField
        label="Meta descripción"
        htmlFor="post-meta-description"
        extra={
          <div
            style={{
              color: metaDescription.length > 160 ? token.colorWarning : token.colorTextSecondary,
            }}
          >
            {metaDescription.length}/160 caracteres (guía ~160)
          </div>
        }
      >
        <Input
          id="post-meta-description"
          value={metaDescription}
          onChange={(e) => onMetaDescriptionChange(e.target.value)}
          placeholder="Meta descripción (opcional)"
        />
      </FormField>

      <FormField label="URL canónica" htmlFor="post-canonical-url">
        <Input
          id="post-canonical-url"
          value={canonicalUrl}
          onChange={(e) => onCanonicalUrlChange(e.target.value)}
          placeholder="https://… (opcional)"
        />
      </FormField>

      <FormField label="Título OpenGraph" htmlFor="post-og-title">
        <Input
          id="post-og-title"
          value={ogTitle}
          onChange={(e) => onOgTitleChange(e.target.value)}
          placeholder="Título para compartir (opcional)"
        />
      </FormField>

      <FormField label="Descripción OpenGraph" htmlFor="post-og-description">
        <Input
          id="post-og-description"
          value={ogDescription}
          onChange={(e) => onOgDescriptionChange(e.target.value)}
          placeholder="Descripción para compartir (opcional)"
        />
      </FormField>

      <FormField label="Imagen OpenGraph">
        <div
          style={{
            display: 'flex',
            flexDirection: 'column',
            gap: token.marginXS,
          }}
        >
          {ogPreviewUrl ? (
            <img
              src={ogPreviewUrl}
              alt={ogImageId ? 'Imagen OpenGraph seleccionada' : 'Imagen destacada (fallback OpenGraph)'}
              style={{
                width: '100%',
                aspectRatio: '4 / 3',
                objectFit: 'cover',
                display: 'block',
                borderRadius: token.borderRadius,
              }}
            />
          ) : null}
          {ogImageId ? (
            <div style={{ display: 'flex', gap: token.marginXS, flexWrap: 'wrap' }}>
              <Button htmlType="button" onClick={onOpenOgPicker}>
                Cambiar imagen OpenGraph
              </Button>
              <Button htmlType="button" danger onClick={onRemoveOgImage}>
                Quitar imagen OpenGraph
              </Button>
            </div>
          ) : (
            <Button htmlType="button" onClick={onOpenOgPicker} style={{ alignSelf: 'flex-start' }}>
              Seleccionar imagen OpenGraph
            </Button>
          )}
          {!ogImageId && hasFeaturedImage ? (
            <div style={{ color: token.colorTextSecondary }}>
              Si no eliges ninguna imagen, se usará la imagen destacada como imagen OpenGraph.
            </div>
          ) : null}
        </div>
      </FormField>

      <FormField label="No indexar" htmlFor="post-robots-noindex">
        <div>
          <Switch
            id="post-robots-noindex"
            checked={robotsNoindex}
            onChange={(checked) => onRobotsNoindexChange(checked)}
          />
        </div>
      </FormField>

      <FormField label="Palabra clave objetivo" htmlFor="post-focus-keyword">
        <Input
          id="post-focus-keyword"
          value={focusKeyword}
          onChange={(e) => onFocusKeywordChange(e.target.value)}
          placeholder="Palabra clave objetivo (opcional)"
        />
      </FormField>
    </section>
  );
}
