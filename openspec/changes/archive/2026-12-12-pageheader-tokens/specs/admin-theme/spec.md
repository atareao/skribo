# Spec Delta

## Purpose
Cerrar la última excepción de espaciado *hardcoded* del panel: el encabezado compartido debe derivar sus separaciones de los tokens del tema.

## MODIFIED Requirements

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
