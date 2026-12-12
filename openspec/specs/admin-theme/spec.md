# admin-theme Specification

## Purpose
Dotar al panel de administración de un sistema de diseño propio (marca verde/teal), un conmutador de modo claro/oscuro y un shell/encabezados consistentes, mejorando su imagen profesional sin tocar el backend.

## Requirements

### Requirement: Tokens de tema de marca
El panel SHALL definir los tokens de marca (color primario verde/teal, radios, tipografía y alturas de control) en un único módulo bajo `admin-ui/src/theme/` y aplicarlos mediante `ConfigProvider theme` de antd.

#### Scenario: Tema aplicado globalmente
- **GIVEN** el panel cargado
- **WHEN** se renderiza cualquier vista del admin
- **THEN** los componentes antd usan el color primario de marca y los tokens definidos en lugar de los valores por defecto de antd

### Requirement: Modo claro/oscuro conmutable
El panel SHALL ofrecer un conmutador claro/oscuro en el shell; SHALL persistir la preferencia en `localStorage` y restaurarla en cargas posteriores; cuando no exista preferencia guardada el modo por defecto SHALL ser oscuro.

#### Scenario: Arranque por defecto
- **GIVEN** que no hay preferencia guardada en `localStorage`
- **WHEN** el panel arranca
- **THEN** se muestra en modo oscuro

#### Scenario: Alternar tema
- **GIVEN** el panel en modo oscuro
- **WHEN** el usuario pulsa el conmutador de tema
- **THEN** el tema cambia a claro sin recargar la página y la preferencia queda guardada en `localStorage`

#### Scenario: Restaurar preferencia
- **GIVEN** una preferencia guardada en claro
- **WHEN** el usuario recarga la página
- **THEN** el panel arranca en modo claro

#### Scenario: Preferencia inválida
- **GIVEN** un valor inválido en la clave de `localStorage` del tema
- **WHEN** el panel arranca
- **THEN** se usa el modo oscuro por defecto sin errores

### Requirement: Shell de navegación con identidad
El shell SHALL mostrar un header con el wordmark «Skribo» y un icono, un menú con iconos y resaltado de la sección activa según la ruta, un dropdown de usuario con el email y la acción de cerrar sesión, y breadcrumbs de la sección actual.

#### Scenario: Sección activa resaltada
- **GIVEN** el usuario en `/admin/posts`
- **WHEN** el shell renderiza
- **THEN** el ítem «Posts» del menú aparece resaltado como activo

#### Scenario: Cerrar sesión desde el dropdown
- **GIVEN** el usuario autenticado
- **WHEN** abre el dropdown de usuario y pulsa «Cerrar sesión»
- **THEN** se ejecuta el logout y se redirige a la pantalla de login

### Requirement: Encabezados de página consistentes
Cada página del admin SHALL usar un componente de encabezado común (título + acciones) y patrones consistentes de tarjeta, estado vacío y estado de carga. El componente de encabezado compartido SHALL tomar sus separaciones (margen inferior del bloque, separación título/subtítulo y gap de las acciones) de los tokens del tema (`theme.useToken()`), sin valores en `rem` *hardcoded*.

#### Scenario: Encabezado uniforme
- **GIVEN** el usuario navega entre Dashboard, Posts, Medios y Settings
- **WHEN** cada vista renderiza
- **THEN** todas muestran un encabezado con el mismo estilo (título y acciones alineadas)

#### Scenario: Separaciones del encabezado desde tokens
- **GIVEN** el componente de encabezado compartido
- **WHEN** se renderiza bajo un tema con tokens de espaciado sobrescritos
- **THEN** sus separaciones reflejan los tokens del tema (y no valores en `rem` *hardcoded*)

### Requirement: Login y Setup con marca
Las pantallas de Login y Setup Wizard SHALL mostrar la identidad de marca (wordmark/icono y paleta verde/teal) en lugar de una tarjeta neutra.

#### Scenario: Login con identidad
- **GIVEN** el usuario sin sesión
- **WHEN** abre `/admin/login`
- **THEN** ve la pantalla de login con el wordmark «Skribo» y la paleta de marca

### Requirement: Accesibilidad y responsive
El panel SHALL mantener contraste suficiente en ambos temas, foco visible en los elementos interactivos y comportamiento Mobile-First (Drawer por debajo de 768px, Sider en escritorio), preservando los atributos `aria` y etiquetas existentes.

#### Scenario: Menú en móvil
- **GIVEN** una pantalla de menos de 768px
- **WHEN** el usuario abre el menú
- **THEN** se muestra un Drawer con el menú y se cierra al seleccionar una sección

### Requirement: Espaciado consistente de los campos
Todo campo del panel SHALL mostrar su etiqueta separada de su control por una separación constante y cada campo SHALL distar de los demás una separación vertical constante, tomadas de los tokens del tema (`theme.useToken()`), en lugar de valores sueltos por página.

#### Scenario: Etiqueta separada del control
- **GIVEN** un campo con etiqueta y control
- **WHEN** se renderiza
- **THEN** la etiqueta queda por encima del control con una separación visible y constante

#### Scenario: Campos con separación uniforme
- **GIVEN** una sección con varios campos
- **WHEN** se renderiza
- **THEN** la separación vertical entre campos es la misma para todos

### Requirement: Componente de campo compartido
Los campos de `Settings`, `PostEditor` y `Media` SHALL componerse con un componente compartido `FormField` (etiqueta + tooltip de ayuda opcional + control) que preserve `htmlFor`/`id` y el nombre accesible de cada control.

#### Scenario: FormField preserva la asociación etiqueta-control
- **GIVEN** un `FormField` con `label` y `htmlFor`
- **WHEN** se renderiza un control con ese `id`
- **THEN** el control queda asociado a su etiqueta (nombre accesible derivado del `<label>`)

#### Scenario: Tooltip de ayuda opcional
- **GIVEN** un `FormField` con tooltip
- **WHEN** el usuario enfoca o pasa el cursor por el icono de ayuda
- **THEN** se muestra la ayuda, con color tomado del tema (contraste correcto en claro y oscuro)

### Requirement: Padding de página coherente
Las páginas del panel SHALL aplicar un padding coherente con el shell, sin duplicarlo, y las secciones/cards SHALL compartir el mismo ritmo de espaciado. La vista de lista de posts SHALL apoyarse en el padding del `Content` del shell y NO añadir un padding de página propio, y sus separaciones internas (cabecera, filtros, paginación) SHALL tomarse de los tokens del tema.

#### Scenario: Sin doble padding
- **GIVEN** una página dentro del shell
- **WHEN** se renderiza
- **THEN** el contenido no acumula dos paddings externos

#### Scenario: La vista de posts no añade padding de página propio
- **GIVEN** el usuario en `/admin/posts`
- **WHEN** la vista de lista renderiza dentro del shell
- **THEN** no aplica un padding de página propio (el ritmo externo lo marca el `Content`)

#### Scenario: Espaciados de la vista desde tokens
- **GIVEN** la vista de lista de posts con su cabecera, filtros y paginación
- **WHEN** se renderiza
- **THEN** las separaciones verticales/horizontales se derivan de los tokens del tema, no de valores sueltos por página
