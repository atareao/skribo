import { Input, theme } from 'antd';
import FormField from '../FormField';

export interface SoftwareSectionProps {
  version: string;
  license: string;
  repositoryUrl: string;
  downloadUrl: string;
  changelogMd: string;
  requirementsMd: string;
  platform: string;
  architecture: string;
  versionError: string | null;
  onVersionChange: (value: string) => void;
  onLicenseChange: (value: string) => void;
  onRepositoryUrlChange: (value: string) => void;
  onDownloadUrlChange: (value: string) => void;
  onChangelogMdChange: (value: string) => void;
  onRequirementsMdChange: (value: string) => void;
  onPlatformChange: (value: string) => void;
  onArchitectureChange: (value: string) => void;
}

export default function SoftwareSection({
  version,
  license,
  repositoryUrl,
  downloadUrl,
  changelogMd,
  requirementsMd,
  platform,
  architecture,
  versionError,
  onVersionChange,
  onLicenseChange,
  onRepositoryUrlChange,
  onDownloadUrlChange,
  onChangelogMdChange,
  onRequirementsMdChange,
  onPlatformChange,
  onArchitectureChange,
}: SoftwareSectionProps) {
  const { token } = theme.useToken();

  return (
    <section style={{ marginBottom: token.margin }}>
      <h3>Metadatos de software</h3>

      <FormField label="Versión" htmlFor="software-version">
        <Input
          id="software-version"
          value={version}
          onChange={(e) => onVersionChange(e.target.value)}
          status={versionError ? 'error' : undefined}
          aria-invalid={versionError ? true : undefined}
          aria-describedby={versionError ? 'software-version-error' : undefined}
          placeholder="1.0.0"
        />
        {versionError ? (
          <div id="software-version-error" style={{ color: token.colorError }}>
            {versionError}
          </div>
        ) : null}
      </FormField>

      <FormField label="Licencia" htmlFor="software-license">
        <Input
          id="software-license"
          value={license}
          onChange={(e) => onLicenseChange(e.target.value)}
          placeholder="MIT, GPL-3.0…"
        />
      </FormField>

      <FormField label="URL del repositorio" htmlFor="software-repository-url">
        <Input
          id="software-repository-url"
          value={repositoryUrl}
          onChange={(e) => onRepositoryUrlChange(e.target.value)}
          placeholder="https://…"
        />
      </FormField>

      <FormField label="URL de descarga" htmlFor="software-download-url">
        <Input
          id="software-download-url"
          value={downloadUrl}
          onChange={(e) => onDownloadUrlChange(e.target.value)}
          placeholder="https://…"
        />
      </FormField>

      <FormField label="Changelog (Markdown)" htmlFor="software-changelog">
        <Input.TextArea
          id="software-changelog"
          value={changelogMd}
          onChange={(e) => onChangelogMdChange(e.target.value)}
          rows={4}
          placeholder="## Cambios"
        />
      </FormField>

      <FormField label="Requisitos" htmlFor="software-requirements">
        <Input.TextArea
          id="software-requirements"
          value={requirementsMd}
          onChange={(e) => onRequirementsMdChange(e.target.value)}
          rows={3}
          placeholder="Requisitos de ejecución"
        />
      </FormField>

      <FormField label="Plataforma" htmlFor="software-platform">
        <Input
          id="software-platform"
          value={platform}
          onChange={(e) => onPlatformChange(e.target.value)}
          placeholder="linux, macos, windows…"
        />
      </FormField>

      <FormField label="Arquitectura" htmlFor="software-architecture">
        <Input
          id="software-architecture"
          value={architecture}
          onChange={(e) => onArchitectureChange(e.target.value)}
          placeholder="x86_64, aarch64…"
        />
      </FormField>
    </section>
  );
}
