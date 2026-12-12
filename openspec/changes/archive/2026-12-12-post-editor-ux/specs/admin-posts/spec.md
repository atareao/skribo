# Spec Delta

## Purpose
Mejorar la experiencia de escritura del editor de posts: disposición de dos columnas con sidebar de ajustes, editor Markdown con barra de herramientas y atajos, vista dividida en vivo, barra de acciones sticky y autoguardado local del borrador, sin alterar la lógica de guardado, la serialización ni el manejo de errores vigentes.

## ADDED Requirements

### Requirement: Disposición de dos columnas con sidebar de ajustes
El editor SHALL mostrar una columna principal (título + contenido) y un sidebar de ajustes con slug, tipo, estado, visibilidad, imagen destacada, términos y metadatos condicionales (podcast/software). Por debajo de 768px SHALL usar pestañas «Escribir» y «Ajustes» en lugar del sidebar.

#### Scenario: Escritorio con sidebar
- **GIVEN** una pantalla de 768px o más
- **WHEN** el usuario abre el editor
- **THEN** se muestra la columna de contenido y, a su derecha, el sidebar de ajustes

#### Scenario: Móvil con pestañas
- **GIVEN** una pantalla de menos de 768px
- **WHEN** el usuario abre el editor
- **THEN** se muestran pestañas «Escribir» y «Ajustes», con el contenido en la primera

### Requirement: Barra de herramientas y atajos de Markdown
El editor SHALL ofrecer una barra de herramientas para insertar formato Markdown (encabezados H1/H2/H3, negrita, cursiva, enlace, lista, cita, código e imagen) que actúe sobre la selección, y atajos de teclado (Ctrl/Cmd+B para negrita, Ctrl/Cmd+I para cursiva, Ctrl/Cmd+K para enlace).

#### Scenario: Insertar formato sobre la selección
- **GIVEN** el usuario ha seleccionado un texto en el contenido
- **WHEN** pulsa el botón de negrita
- **THEN** el texto seleccionado queda envuelto en `**…**` y la selección se conserva

#### Scenario: Atajo de negrita
- **GIVEN** el foco está en el área de contenido con texto seleccionado
- **WHEN** el usuario pulsa Ctrl/Cmd+B
- **THEN** se aplica el mismo formato que el botón de negrita

### Requirement: Vista dividida en vivo
El editor SHALL permitir alternar entre los modos «Editar», «Previa» y «Dividido»; en el modo «Dividido» SHALL mostrar el contenido y su previsualización lado a lado.

#### Scenario: Alternar a vista dividida
- **GIVEN** el editor en modo «Editar»
- **WHEN** el usuario selecciona «Dividido»
- **THEN** se muestran el área de contenido y la previsualización renderizada simultáneamente

### Requirement: Barra de acciones sticky
El editor SHALL mostrar una barra de acciones fija con la acción de guardar/publicar, un indicador de cambios sin guardar y un recuento de palabras del contenido.

#### Scenario: Indicador de cambios sin guardar
- **GIVEN** un post cargado sin modificaciones
- **WHEN** el usuario modifica el contenido
- **THEN** la barra indica que hay cambios sin guardar y, tras guardar correctamente, vuelve a estado limpio

#### Scenario: Recuento de palabras
- **GIVEN** un contenido con texto
- **WHEN** el usuario escribe
- **THEN** la barra muestra el número de palabras actualizado

### Requirement: Autoguardado local del borrador
El editor SHALL autoguardar el borrador en `localStorage` (clave por post: `skribo-post-draft:<id|new>`), de forma que al reabrir el editor con cambios sin guardar SHALL ofrecerse restaurarlos, y SHALL avisar antes de salir con cambios sin guardar. El autoguardado local NO SHALL afectar al backend.

#### Scenario: Recuperar borrador
- **GIVEN** el usuario editó el contenido y cerró sin guardar
- **WHEN** vuelve a abrir el editor del mismo post
- **THEN** puede restaurar el borrador local guardado

#### Scenario: Borrador descartado tras guardar
- **GIVEN** un borrador local existente
- **WHEN** el usuario guarda el post correctamente en el servidor
- **THEN** el borrador local se elimina