# http-service Specification

## Purpose
Expone el proceso `serve` de Skribo: un servidor HTTP que arranca, registra su actividad
y ofrece un endpoint de salud que orquestadores y sondas de contenedor pueden consultar.

## Requirements

### Requirement: Endpoint de salud
El proceso `serve` SHALL exponer `GET /health` y responder con estado HTTP `200` y un
cuerpo JSON que indique que el servicio está operativo.

#### Scenario: Servicio en marcha
- **WHEN** un cliente envía `GET /health` a un servidor `serve` en ejecución
- **THEN** la respuesta tiene estado `200` y un cuerpo JSON con `status` igual a `"ok"`

#### Scenario: Servicio recién arrancado
- **WHEN** el proceso `serve` ha terminado de arrancar y aún no ha recibido otra petición
- **THEN** `GET /health` ya responde `200`

### Requirement: Enlace configurable de escucha
El servidor SHALL escuchar en la interfaz y el puerto indicados por la configuración de
arranque, usando `0.0.0.0:8080` como valores por defecto.

#### Scenario: Valores por defecto
- **WHEN** el proceso arranca sin variables de entorno de host y puerto
- **THEN** el servidor escucha en `0.0.0.0:8080`

#### Scenario: Puerto personalizado
- **WHEN** la configuración de arranque define un puerto libre distinto
- **THEN** el servidor escucha en ese puerto y `GET /health` responde en él

### Requirement: Registro estructurado de actividad
El proceso SHALL emitir logs estructurados cuyo nivel mínimo de detalle sea configurable
en el arranque.

#### Scenario: Arranque registrado
- **WHEN** el servidor inicia
- **THEN** emite al menos un registro de log indicando la dirección de escucha

### Requirement: Apagado ordenado
El proceso SHALL finalizar de forma ordenada al recibir una señal de terminación.

#### Scenario: Terminación por señal
- **WHEN** el proceso recibe `SIGTERM` mientras atiende peticiones
- **THEN** deja de aceptar conexiones nuevas y termina sin dejar el puerto ocupado
