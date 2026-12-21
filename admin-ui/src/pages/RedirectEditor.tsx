import { useCallback, useEffect, useRef, useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import {
  Alert,
  Button,
  Empty,
  Input,
  Modal,
  Result,
  Select,
  Skeleton,
  Space,
  Typography,
  message,
} from 'antd';
import PageHeader from '../components/PageHeader.tsx';
import RedirectPatternBuilder from '../components/RedirectPatternBuilder.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import {
  useCreateRedirect,
  useDeleteRedirect,
  useRedirect,
  useUpdateRedirect,
} from '../hooks/useRedirects';
import type { NewRedirect } from '../types/redirects';

const { Text } = Typography;

const STATUS_CODE_OPTIONS = [301, 302, 307, 308].map((code) => ({
  value: code,
  label: String(code),
}));

const SAME_SITE_PATH_MESSAGE = 'debe ser un path same-site (p. ej. /ruta-antigua)';

function isUnsafeSameSitePath(value: string): boolean {
  if (!value.startsWith('/')) return true;
  if (value.startsWith('//')) return true;
  if (value.startsWith('/\\')) return true;
  if (/[\r\n]/.test(value)) return true;
  const lower = value.toLowerCase();
  if (lower.startsWith('/%2f') || lower.startsWith('/%5c')) return true;
  if (lower.includes('%0d') || lower.includes('%0a')) return true;
  return false;
}

/** Sustituye tokens `{...}` por `X` (misma idea que `strip_placeholder_tokens` del backend). */
function stripPlaceholderTokens(value: string): string {
  return value.replace(/\{[A-Za-z0-9_]+\}/g, 'X');
}

function hasPlaceholderTokens(value: string): boolean {
  return /\{[A-Za-z0-9_]+\}/.test(value);
}

function normalizePathForCompare(value: string): string {
  const trimmed = value.trim();
  const withoutTrailing = trimmed.length > 1 ? trimmed.replace(/\/+$/, '') : trimmed;
  return withoutTrailing.toLowerCase();
}

export interface RedirectFormState {
  from_path: string;
  pattern: string;
  to_path: string;
  status_code: number;
}

export interface RedirectFieldErrors {
  from?: string;
  to?: string;
}

const EMPTY_FORM: RedirectFormState = {
  from_path: '',
  pattern: '',
  to_path: '',
  status_code: 301,
};

function validateRedirectForm(form: RedirectFormState): RedirectFieldErrors {
  const errors: RedirectFieldErrors = {};
  const from = form.from_path.trim();
  const to = form.to_path.trim();
  const hasPattern = form.pattern.trim() !== '';

  if (!from) {
    errors.from = 'El origen es obligatorio y debe empezar por /';
  } else if (!hasPattern && isUnsafeSameSitePath(from)) {
    errors.from = `El origen ${SAME_SITE_PATH_MESSAGE}`;
  }

  if (!to) {
    errors.to = 'El destino es obligatorio y debe empezar por /';
  } else {
    const skeleton = hasPlaceholderTokens(to) ? stripPlaceholderTokens(to) : to;
    if (isUnsafeSameSitePath(skeleton)) {
      errors.to = `El destino ${SAME_SITE_PATH_MESSAGE}`;
    }
  }

  if (
    !errors.from &&
    !errors.to &&
    !hasPattern &&
    normalizePathForCompare(from) === normalizePathForCompare(to)
  ) {
    errors.to = 'El destino no puede resolver al mismo path que el origen';
  }
  return errors;
}

function buildPayload(form: RedirectFormState): NewRedirect {
  const pattern = form.pattern.trim();
  return {
    from_path: form.from_path.trim(),
    to_path: form.to_path.trim(),
    status_code: form.status_code,
    pattern: pattern ? pattern : null,
  };
}

function Field({
  label,
  htmlFor,
  extra,
  error,
  children,
}: {
  label: string;
  htmlFor?: string;
  extra?: string;
  error?: string | null;
  children: React.ReactNode;
}) {
  return (
    <div style={{ marginBottom: 16 }}>
      <label
        htmlFor={htmlFor}
        style={{ display: 'block', fontWeight: 600, marginBottom: 4 }}
      >
        {label}
      </label>
      {children}
      {error ? (
        <Text type="danger" style={{ display: 'block', marginTop: 4, fontSize: 12 }}>
          {error}
        </Text>
      ) : extra ? (
        <Text type="secondary" style={{ display: 'block', marginTop: 4, fontSize: 12 }}>
          {extra}
        </Text>
      ) : null}
    </div>
  );
}

/**
 * Editor de redirección (`/admin/redirects/:id`) y creación
 * (`/admin/redirects/new`). Mobile-First: campos al 100% y acciones adaptadas.
 */
export default function RedirectEditor() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const isMobile = useIsMobile();

  const isCreate = !id;

  const { data: redirect, isLoading, error } = useRedirect(id);
  const createRedirect = useCreateRedirect();
  const updateRedirect = useUpdateRedirect();
  const deleteRedirect = useDeleteRedirect();

  const [form, setForm] = useState<RedirectFormState>(EMPTY_FORM);
  const [fieldErrors, setFieldErrors] = useState<RedirectFieldErrors>({});

  const lastSyncKey = useRef<string | null>(null);
  const syncKey = redirect ? `${redirect.id}:${redirect.updated_at ?? ''}` : null;
  useEffect(() => {
    if (!redirect || syncKey === null || syncKey === lastSyncKey.current) return;
    lastSyncKey.current = syncKey;
    setForm({
      from_path: redirect.from_path,
      pattern: redirect.pattern ?? '',
      to_path: redirect.to_path,
      status_code: redirect.status_code,
    });
  }, [redirect, syncKey]);

  const patchForm = useCallback((patch: Partial<RedirectFormState>) => {
    setForm((prev) => ({ ...prev, ...patch }));
  }, []);

  const handleSave = useCallback(async () => {
    const errors = validateRedirectForm(form);
    setFieldErrors(errors);
    if (errors.from || errors.to) return;

    try {
      if (isCreate) {
        const created = await createRedirect.mutateAsync(buildPayload(form));
        message.success('Redirección creada');
        navigate(`/admin/redirects/${encodeURIComponent(created.id)}`, { replace: true });
      } else if (redirect) {
        await updateRedirect.mutateAsync({
          id: String(redirect.id),
          payload: buildPayload(form),
        });
        message.success('Redirección guardada');
      }
    } catch (err) {
      message.error(err instanceof Error ? err.message : 'Error al guardar la redirección');
    }
  }, [form, isCreate, redirect, createRedirect, updateRedirect, navigate]);

  const handleDelete = useCallback(() => {
    if (!redirect) return;
    Modal.confirm({
      title: 'Eliminar redirección',
      content: `¿Seguro que quieres eliminar la redirección de «${redirect.from_path}» a «${redirect.to_path}»?`,
      okText: 'Eliminar',
      okButtonProps: { danger: true },
      cancelText: 'Cancelar',
      onOk: async () => {
        try {
          await deleteRedirect.mutateAsync(String(redirect.id));
          message.success('Redirección eliminada');
          navigate('/admin/redirects');
        } catch (err) {
          message.error(err instanceof Error ? err.message : 'Error al eliminar la redirección');
        }
      },
    });
  }, [redirect, deleteRedirect, navigate]);

  if (!isCreate && isLoading) {
    return (
      <div aria-busy="true" aria-label="Cargando redirección">
        <Skeleton active title paragraph={{ rows: 6 }} />
      </div>
    );
  }

  if (!isCreate && error) {
    const rawMessage = error instanceof Error ? error.message : String(error);
    if (/no encontrad|404/i.test(rawMessage)) {
      return (
        <Result
          status="404"
          title="Redirección no encontrada"
          subTitle="La redirección que buscas no existe o ha sido eliminada."
          extra={
            <Button type="primary" onClick={() => navigate('/admin/redirects')}>
              Volver a redirecciones
            </Button>
          }
        />
      );
    }
    return (
      <Alert
        type="error"
        showIcon
        message="Error al cargar la redirección"
        description={rawMessage}
      />
    );
  }

  if (!isCreate && !redirect) {
    return <Empty description="Redirección no encontrada" />;
  }

  const saving = createRedirect.isPending || updateRedirect.isPending;

  const actions = (
    <Space wrap size={isMobile ? 'small' : 'middle'}>
      {!isCreate ? (
        <Button danger onClick={handleDelete} loading={deleteRedirect.isPending}>
          Eliminar
        </Button>
      ) : null}
      <Button type="primary" onClick={() => void handleSave()} loading={saving}>
        {isCreate ? 'Crear redirección' : 'Guardar cambios'}
      </Button>
    </Space>
  );

  return (
    <div>
      <PageHeader
        title={isCreate ? 'Nueva redirección' : redirect?.from_path || 'Editor de redirección'}
        description={
          isCreate
            ? 'Crea una redirección exacta o con patrón.'
            : redirect
              ? `${redirect.from_path} → ${redirect.to_path} · ${redirect.status_code}`
              : undefined
        }
        extra={actions}
      />

      <div style={{ maxWidth: 820, width: '100%' }}>
        <Field
          label="Origen (from_path)"
          htmlFor="redirect-from"
          error={fieldErrors.from}
          extra="Path exacto a redirigir (p. ej. /ruta-antigua). Si defines un patrón, actúa como identificador."
        >
          <Input
            id="redirect-from"
            aria-label="Origen"
            placeholder="/ruta-antigua"
            value={form.from_path}
            status={fieldErrors.from ? 'error' : undefined}
            aria-invalid={fieldErrors.from ? true : undefined}
            onChange={(e) => patchForm({ from_path: e.target.value })}
          />
        </Field>

        <div style={{ marginBottom: 16 }}>
          <Text strong style={{ display: 'block', marginBottom: 4 }}>
            Patrón (opcional)
          </Text>
          <RedirectPatternBuilder
            value={form.pattern}
            onChange={(pattern) => patchForm({ pattern })}
            sampleToPath={form.to_path}
          />
        </div>

        <Field
          label="Destino (to_path)"
          htmlFor="redirect-to"
          error={fieldErrors.to}
          extra="Path same-site de destino. Admite los tokens del patrón (p. ej. /blog/{slug}/)."
        >
          <Input
            id="redirect-to"
            aria-label="Destino"
            placeholder="/ruta-nueva"
            value={form.to_path}
            status={fieldErrors.to ? 'error' : undefined}
            aria-invalid={fieldErrors.to ? true : undefined}
            onChange={(e) => patchForm({ to_path: e.target.value })}
          />
        </Field>

        <Field label="Código HTTP" htmlFor="redirect-status">
          <Select<number>
            id="redirect-status"
            aria-label="Código HTTP"
            style={{ width: isMobile ? '100%' : 200 }}
            value={form.status_code}
            options={STATUS_CODE_OPTIONS}
            onChange={(status_code) => patchForm({ status_code })}
          />
        </Field>
      </div>
    </div>
  );
}
