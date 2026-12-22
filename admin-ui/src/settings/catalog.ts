/**
 * Catálogo de etiquetas amigables y tooltips para los ajustes del sitio.
 *
 * Clave = clave COMPLETA del setting (`<categoría>.<campo>`, p. ej.
 * `general.site_url`). Toda clave conocida debe tener etiqueta y tooltip no
 * vacíos; para claves no catalogadas las helpers devuelven la propia clave
 * (etiqueta) o cadena vacía (tooltip), sin romper la vista.
 */

export interface SettingMeta {
  label: string;
  tooltip: string;
}

/** Nombre legible por categoría. */
export const CATEGORY_LABELS: Record<string, string> = {
  general: 'General',
  auth: 'Autenticación',
  mcp: 'MCP',
  media: 'Multimedia',
  matrix: 'Matrix',
  valet: 'Valet',
  mastodon: 'Mastodon',
  opengist: 'OpenGist',
  umami: 'Umami',
  mail: 'Correo',
  seo: 'SEO',
};

/** Etiqueta amigable + tooltip por clave completa de setting. */
export const SETTING_META: Record<string, SettingMeta> = {
  // ── general ────────────────────────────────────────────────────────────
  'general.site_title': {
    label: 'Título del sitio',
    tooltip: 'Nombre del sitio mostrado en la cabecera y en el título de las páginas.',
  },
  'general.site_description': {
    label: 'Descripción del sitio',
    tooltip: 'Texto breve que resume el sitio; se usa en la meta description y en listados.',
  },
  'general.site_url': {
    label: 'URL del sitio',
    tooltip: 'Dirección pública canónica del sitio, con esquema (https://…) y sin barra final.',
  },
  'general.author_name': {
    label: 'Nombre del autor',
    tooltip: 'Nombre visible del autor del sitio en metadatos y feeds.',
  },
  'general.language': {
    label: 'Idioma',
    tooltip: 'Código de idioma del sitio (p. ej. es o es-ES).',
  },
  'general.timezone': {
    label: 'Zona horaria',
    tooltip: 'Zona horaria IANA para fechas y horas del sitio (p. ej. Europe/Madrid).',
  },
  'general.posts_per_page': {
    label: 'Posts por página',
    tooltip: 'Número de publicaciones mostradas por página en el listado público.',
  },
  'general.log_level': {
    label: 'Nivel de registro',
    tooltip: 'Verbosity de los logs del servidor (p. ej. info, debug, warn).',
  },

  // ── auth ───────────────────────────────────────────────────────────────
  'auth.oidc_issuer': {
    label: 'Emisor OIDC',
    tooltip: 'URL del emisor OIDC (Pocket ID) usado para el inicio de sesión.',
  },
  'auth.oidc_client_id': {
    label: 'ID de cliente OIDC',
    tooltip: 'Identificador público de la aplicación registrada en Pocket ID.',
  },
  'auth.oidc_client_secret': {
    label: 'Secreto del cliente OIDC',
    tooltip: 'Secreto del cliente en Pocket ID; se guarda enmascarado.',
  },
  'auth.oidc_redirect_uri': {
    label: 'URI de redirección OIDC',
    tooltip: 'URL de retorno tras autenticarte en Pocket ID (p. ej. https://…/auth/callback).',
  },
  'auth.admin_email': {
    label: 'Correo del administrador',
    tooltip: 'Dirección de correo de la cuenta administradora con acceso al panel.',
  },
  'auth.session_secret': {
    label: 'Secreto de sesión',
    tooltip: 'Clave con la que se firma la cookie de sesión. Cambiarla invalida las sesiones activas.',
  },
  'auth.setup_completed': {
    label: 'Instalación completada',
    tooltip: 'Indica si el asistente de instalación (/admin/setup) ya se ha completado.',
  },

  // ── mcp ────────────────────────────────────────────────────────────────
  'mcp.enabled': {
    label: 'Activado',
    tooltip: 'Habilita el servidor MCP expuesto en /mcp.',
  },
  'mcp.transport': {
    label: 'Transporte',
    tooltip: 'Transporte del servidor MCP (p. ej. http).',
  },
  'mcp.http_path': {
    label: 'Ruta HTTP',
    tooltip: 'Ruta pública del endpoint MCP por HTTP (p. ej. /mcp).',
  },
  'mcp.bearer_token': {
    label: 'Token Bearer',
    tooltip: 'Token que deben presentar los clientes MCP en la cabecera Authorization. Se guarda enmascarado.',
  },

  // ── media ──────────────────────────────────────────────────────────────
  'media.max_size_mb': {
    label: 'Tamaño máximo (MB)',
    tooltip: 'Tamaño máximo en megabytes al subir un archivo multimedia.',
  },
  'media.allowed_mime_types': {
    label: 'Tipos MIME permitidos',
    tooltip: 'Lista de tipos MIME admitidos al subir, separados por comas (p. ej. image/png, image/jpeg).',
  },
  'media.thumbnail_widths': {
    label: 'Anchos de miniaturas',
    tooltip: 'Anchos en píxeles de las variantes generadas al subir una imagen, separados por comas.',
  },

  // ── matrix ─────────────────────────────────────────────────────────────
  'matrix.enabled': {
    label: 'Activado',
    tooltip: 'Habilita el envío de notificaciones a Matrix.',
  },
  'matrix.homeserver': {
    label: 'Servidor Matrix',
    tooltip: 'URL del homeserver Matrix (p. ej. https://matrix.example.com).',
  },
  'matrix.room_id': {
    label: 'ID de sala',
    tooltip: 'Identificador de la sala de Matrix donde se publican los avisos (p. ej. !…:example.com).',
  },
  'matrix.access_token': {
    label: 'Token de acceso',
    tooltip: 'Token de acceso del bot de Matrix. Se guarda enmascarado.',
  },

  // ── valet ──────────────────────────────────────────────────────────────
  'valet.enabled': {
    label: 'Activado',
    tooltip: 'Habilita la integración con Valet.',
  },
  'valet.endpoint': {
    label: 'Endpoint',
    tooltip: 'URL del endpoint de Valet.',
  },
  'valet.api_key': {
    label: 'Clave de API',
    tooltip: 'Clave de API de Valet. Se guarda enmascarada.',
  },

  // ── mastodon ───────────────────────────────────────────────────────────
  'mastodon.enabled': {
    label: 'Activado',
    tooltip: 'Habilita la sincronización de comentarios con Mastodon.',
  },
  'mastodon.instance_url': {
    label: 'URL de la instancia',
    tooltip: 'Dirección de la instancia de Mastodon (p. ej. https://mastodon.social).',
  },
  'mastodon.client_id': {
    label: 'ID de cliente',
    tooltip: 'Identificador de la aplicación registrada en la instancia de Mastodon.',
  },
  'mastodon.client_secret': {
    label: 'Secreto del cliente',
    tooltip: 'Secreto de la aplicación en Mastodon. Se guarda enmascarado.',
  },
  'mastodon.access_token': {
    label: 'Token de acceso',
    tooltip: 'Token de acceso OAuth2 en Mastodon. Se guarda enmascarado.',
  },

  // ── opengist ───────────────────────────────────────────────────────────
  'opengist.enabled': {
    label: 'Activado',
    tooltip: 'Habilita la incrustación de gists de OpenGist ({{gist:ID}}).',
  },
  'opengist.instance_url': {
    label: 'URL de la instancia',
    tooltip: 'Dirección de la instancia de OpenGist (p. ej. https://gist.example.com).',
  },
  'opengist.api_token': {
    label: 'Token de API',
    tooltip: 'Token personal de API de OpenGist. Se guarda enmascarado.',
  },

  // ── umami ──────────────────────────────────────────────────────────────
  'umami.enabled': {
    label: 'Activado',
    tooltip: 'Habilita la analítica web de Umami (sin cookies).',
  },
  'umami.script_url': {
    label: 'URL del script',
    tooltip: 'Dirección del script de seguimiento de Umami (p. ej. https://…/script.js).',
  },
  'umami.website_id': {
    label: 'ID del sitio web',
    tooltip: 'Identificador del sitio registrado en Umami (UUID).',
  },

  // ── mail ───────────────────────────────────────────────────────────────
  'mail.enabled': {
    label: 'Activado',
    tooltip: 'Habilita el envío de correo a través de la API de apimail.',
  },
  'mail.api_url': {
    label: 'URL de la API',
    tooltip: 'Dirección base de la API de apimail (p. ej. https://apimail.example.com).',
  },
  'mail.api_key': {
    label: 'Clave de API',
    tooltip: 'Clave de API de apimail. Se guarda enmascarada.',
  },
  'mail.from_email': {
    label: 'Correo remitente',
    tooltip: 'Dirección que aparece como remitente de los correos salientes.',
  },
  'mail.from_name': {
    label: 'Nombre remitente',
    tooltip: 'Nombre visible junto al correo remitente de los correos salientes.',
  },

  // ── seo ────────────────────────────────────────────────────────────────
  'seo.robots_txt': {
    label: 'robots.txt',
    tooltip:
      'Contenido completo servido en /robots.txt. Si se deja vacío se sirve el robots.txt generado por defecto, que incluye la referencia al sitemap.',
  },
  'seo.google_site_verification': {
    label: 'Verificación de Google',
    tooltip:
      'Código de verificación de Google Search Console; se publica en la meta google-site-verification de las páginas.',
  },
  'seo.bing_site_verification': {
    label: 'Verificación de Bing',
    tooltip:
      'Código de verificación de Bing Webmaster Tools; se publica en la meta msvalidate.01 de las páginas.',
  },
  'seo.title_template': {
    label: 'Plantilla de título',
    tooltip:
      'Plantilla del título de las páginas. Placeholders: {page_title} (título de la página) y {site_name} (nombre del sitio). Por defecto: {page_title} - {site_name}.',
  },
};

/**
 * Nombre legible de una categoría.
 * Fallback: la categoría capitalizada, o la propia clave si no es posible.
 */
export function categoryLabel(cat: string): string {
  const known = CATEGORY_LABELS[cat];
  if (known) return known;
  if (cat.length === 0) return cat;
  return cat.charAt(0).toUpperCase() + cat.slice(1);
}

/** Etiqueta amigable por clave completa; fallback a la clave. */
export function labelFor(key: string): string {
  return SETTING_META[key]?.label ?? key;
}

/** Tooltip por clave completa; fallback a cadena vacía (sin icono). */
export function tooltipFor(key: string): string {
  return SETTING_META[key]?.tooltip ?? '';
}
