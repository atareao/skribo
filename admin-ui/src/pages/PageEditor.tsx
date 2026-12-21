import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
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
  Tabs,
  Typography,
  message,
} from 'antd';
import PageHeader from '../components/PageHeader.tsx';
import MarkdownEditor from '../components/MarkdownEditor.tsx';
import { useIsMobile } from '../hooks/useIsMobile.ts';
import { useCreatePage, useDeletePage, usePage, useUpdatePage } from '../hooks/usePages';
import type { NewPagePayload, PageStatus } from '../types/content';

const { Text } = Typography;
const { TextArea } = Input;

const STATUS_OPTIONS: { value: PageStatus; label: string }[] = [
  { value: 'draft', label: 'Borrador' },
  { value: 'published', label: 'Publicado' },
  { value: 'archived', label: 'Archivado' },
];

const DEFAULT_TEMPLATE = 'page.html.j2';

type TabKey = 'contenido' | 'seo' | 'publicacion';

interface PageFormState {
  title: string;
  slug: string;
  content_md: string;
  seo_title: string;
  seo_description: string;
  seo_json_ld: string;
  status: PageStatus;
  template: string;
}

const EMPTY_FORM: PageFormState = {
  title: '',
  slug: '',
  content_md: '',
  seo_title: '',
  seo_description: '',
  seo_json_ld: '',
  status: 'draft',
  template: DEFAULT_TEMPLATE,
};

function buildPayload(form: PageFormState): NewPagePayload {
  return {
    title: form.title.trim(),
    slug: form.slug.trim().toLowerCase(),
    content_md: form.content_md,
    seo_title: form.seo_title.trim() || null,
    seo_description: form.seo_description.trim() || null,
    seo_json_ld: form.seo_json_ld.trim() || null,
    status: form.status,
    template: form.template.trim() || DEFAULT_TEMPLATE,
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

function validateSlug(slug: string): string | null {
  const trimmed = slug.trim();
  if (trimmed === '') return null;
  if (!/^[a-z0-9]+(?:-[a-z0-9]+)*$/i.test(trimmed)) {
    return 'El slug solo admite letras, números y guiones';
  }
  return null;
}

/**
 * Editor de página (`/admin/pages/:id`) y creación (`/admin/pages/new`) con 3
 * pestañas: Contenido, SEO y Publicación. Mobile-First: los campos ocupan el
 * 100% del ancho y las pestañas/acciones se adaptan en pantallas pequeñas.
 */
export default function PageEditor() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const isMobile = useIsMobile();

  const isCreate = !id;

  const { data: page, isLoading, error } = usePage(id);
  const createPage = useCreatePage();
  const updatePage = useUpdatePage();
  const deletePage = useDeletePage();

  const [activeTab, setActiveTab] = useState<TabKey>('contenido');
  const [form, setForm] = useState<PageFormState>(EMPTY_FORM);

  // Sincroniza el formulario cuando llega/cambia la página (p.ej. tras PUT).
  const lastSyncKey = useRef<string | null>(null);
  const syncKey = page
    ? `${page.id}:${page.updated_at ?? ''}:${page.status ?? ''}`
    : null;
  useEffect(() => {
    if (!page || syncKey === null || syncKey === lastSyncKey.current) return;
    lastSyncKey.current = syncKey;
    setForm({
      title: page.title,
      slug: page.slug ?? '',
      content_md: page.content_md ?? '',
      seo_title: page.seo_title ?? '',
      seo_description: page.seo_description ?? '',
      seo_json_ld: page.seo_json_ld ?? '',
      status: page.status,
      template: page.template || DEFAULT_TEMPLATE,
    });
  }, [page, syncKey]);

  const slugError = useMemo(() => validateSlug(form.slug), [form.slug]);

  const patchForm = useCallback((patch: Partial<PageFormState>) => {
    setForm((prev) => ({ ...prev, ...patch }));
  }, []);

  const handleSave = useCallback(async () => {
    if (!form.title.trim()) {
      message.error('El título es obligatorio');
      setActiveTab('contenido');
      return;
    }
    if (!form.slug.trim()) {
      message.error('El slug es obligatorio');
      setActiveTab('contenido');
      return;
    }
    if (slugError) {
      message.error(slugError);
      setActiveTab('contenido');
      return;
    }
    try {
      if (isCreate) {
        const created = await createPage.mutateAsync(buildPayload(form));
        message.success('Página creada');
        navigate(`/admin/pages/${created.id}`, { replace: true });
      } else if (page) {
        await updatePage.mutateAsync({ id: String(page.id), payload: buildPayload(form) });
        message.success('Página guardada');
      }
    } catch (err) {
      message.error(err instanceof Error ? err.message : 'Error al guardar la página');
    }
  }, [form, slugError, isCreate, page, createPage, updatePage, navigate]);

  const handleDelete = useCallback(() => {
    if (!page) return;
    Modal.confirm({
      title: 'Eliminar página',
      content: `¿Seguro que quieres eliminar «${page.title}»? Esta acción no se puede deshacer.`,
      okText: 'Eliminar',
      okButtonProps: { danger: true },
      cancelText: 'Cancelar',
      onOk: async () => {
        try {
          await deletePage.mutateAsync(String(page.id));
          message.success('Página eliminada');
          navigate('/admin/pages');
        } catch (err) {
          message.error(err instanceof Error ? err.message : 'Error al eliminar la página');
        }
      },
    });
  }, [page, deletePage, navigate]);

  if (!isCreate && isLoading) {
    return (
      <div aria-busy="true" aria-label="Cargando página">
        <Skeleton active title paragraph={{ rows: 8 }} />
      </div>
    );
  }

  if (!isCreate && error) {
    const rawMessage = error instanceof Error ? error.message : String(error);
    if (/no encontrad|404/i.test(rawMessage)) {
      return (
        <Result
          status="404"
          title="Página no encontrada"
          subTitle="La página que buscas no existe o ha sido eliminada."
          extra={
            <Button type="primary" onClick={() => navigate('/admin/pages')}>
              Volver a páginas
            </Button>
          }
        />
      );
    }
    return (
      <Alert
        type="error"
        showIcon
        message="Error al cargar la página"
        description={rawMessage}
      />
    );
  }

  if (!isCreate && !page) {
    return <Empty description="Página no encontrada" />;
  }

  const saving = createPage.isPending || updatePage.isPending;

  const actions = (
    <Space wrap size={isMobile ? 'small' : 'middle'}>
      {!isCreate ? (
        <Button danger onClick={handleDelete} loading={deletePage.isPending}>
          Eliminar
        </Button>
      ) : null}
      <Button type="primary" onClick={() => void handleSave()} loading={saving}>
        {isCreate ? 'Crear página' : 'Guardar cambios'}
      </Button>
    </Space>
  );

  const contentTab = (
    <div style={{ maxWidth: 820, width: '100%' }}>
      <Field label="Título" htmlFor="page-title">
        <Input
          id="page-title"
          aria-label="Título de la página"
          placeholder="Título de la página"
          value={form.title}
          onChange={(e) => patchForm({ title: e.target.value })}
        />
      </Field>
      <Field
        label="Slug"
        htmlFor="page-slug"
        error={slugError}
        extra="Identificador en la URL (p. ej. sobre-nosotros)."
      >
        <Input
          id="page-slug"
          aria-label="Slug de la página"
          status={slugError ? 'error' : undefined}
          placeholder="slug-de-la-pagina"
          value={form.slug}
          onChange={(e) => patchForm({ slug: e.target.value })}
        />
      </Field>
      <div>
        <Text strong style={{ display: 'block', marginBottom: 8 }}>
          Contenido
        </Text>
        <MarkdownEditor
          value={form.content_md}
          onChange={(next) => patchForm({ content_md: next })}
          placeholder="Contenido de la página en Markdown..."
        />
      </div>
    </div>
  );

  const seoTab = (
    <div style={{ maxWidth: 820, width: '100%' }}>
      <Field label="Título SEO" htmlFor="page-seo-title">
        <Input
          id="page-seo-title"
          aria-label="Título SEO"
          placeholder="(opcional; si se deja vacío se usa el título)"
          value={form.seo_title}
          onChange={(e) => patchForm({ seo_title: e.target.value })}
        />
      </Field>
      <Field label="Descripción SEO" htmlFor="page-seo-description">
        <TextArea
          id="page-seo-description"
          aria-label="Descripción SEO"
          rows={3}
          placeholder="(opcional)"
          value={form.seo_description}
          onChange={(e) => patchForm({ seo_description: e.target.value })}
        />
      </Field>
      <Field label="JSON-LD" htmlFor="page-seo-json-ld">
        <TextArea
          id="page-seo-json-ld"
          aria-label="JSON-LD SEO"
          rows={6}
          style={{ fontFamily: 'monospace' }}
          placeholder='{"@context":"https://schema.org", ...}'
          value={form.seo_json_ld}
          onChange={(e) => patchForm({ seo_json_ld: e.target.value })}
        />
      </Field>
    </div>
  );

  const publishTab = (
    <div style={{ maxWidth: 820, width: '100%' }}>
      <Field label="Estado" htmlFor="page-status">
        <Select<PageStatus>
          id="page-status"
          aria-label="Estado"
          style={{ width: '100%' }}
          value={form.status}
          onChange={(status) => patchForm({ status })}
          options={STATUS_OPTIONS}
        />
      </Field>
      <Field
        label="Plantilla"
        htmlFor="page-template"
        extra={`Plantilla pública para renderizar la página. Por defecto ${DEFAULT_TEMPLATE}.`}
      >
        <Input
          id="page-template"
          aria-label="Plantilla"
          placeholder={DEFAULT_TEMPLATE}
          value={form.template}
          onChange={(e) => patchForm({ template: e.target.value })}
        />
      </Field>
    </div>
  );

  const tabItems = [
    { key: 'contenido', label: 'Contenido', children: contentTab },
    { key: 'seo', label: 'SEO', children: seoTab },
    { key: 'publicacion', label: 'Publicación', children: publishTab },
  ];

  return (
    <div>
      <PageHeader
        title={isCreate ? 'Nueva página' : page?.title || 'Editor de página'}
        description={
          isCreate
            ? 'Crea una página estática del sitio.'
            : page
              ? `/${page.slug} · ${STATUS_OPTIONS.find((s) => s.value === page.status)?.label ?? page.status}`
              : undefined
        }
        extra={actions}
      />

      <Tabs
        activeKey={activeTab}
        onChange={(key) => setActiveTab(key as TabKey)}
        items={tabItems}
        tabBarGutter={isMobile ? 12 : 24}
        tabBarStyle={{ whiteSpace: 'nowrap' }}
      />
    </div>
  );
}
