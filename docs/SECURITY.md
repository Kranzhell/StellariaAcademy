# Política de seguridad de Stellaria Academy

## Versiones soportadas

Stellaria Academy todavía no tiene versiones públicas. No existe una rama o
versión con soporte de seguridad garantizado. La política de soporte se
definirá antes del primer release.

## Reportar una vulnerabilidad

No publiques vulnerabilidades en issues, pull requests, discusiones ni otros
canales públicos.

Utiliza el reporte privado de vulnerabilidades de GitHub:

1. Abre la pestaña **Security** del repositorio.
2. Accede a **Advisories**.
3. Selecciona **Report a vulnerability**.
4. Envía la información necesaria para reproducir y evaluar el problema.

Incluye, cuando aplique:

- componente y versión o commit afectados;
- impacto posible;
- prerrequisitos y pasos de reproducción;
- prueba de concepto mínima, sin datos reales;
- mitigaciones conocidas.

GitHub notificará a los responsables y permitirá coordinar la corrección
mediante un Security Advisory privado. El propietario debe mantener habilitado
**Private vulnerability reporting**. No se publica un correo mientras no exista
un buzón dedicado y monitorizado.

## Divulgación coordinada

- Mantén privados los detalles hasta disponer de corrección o mitigación.
- No accedas, modifiques ni conserves datos personales ajenos.
- No realices pruebas destructivas, denegación de servicio ni ingeniería
  social.
- Concede tiempo razonable para investigar antes de divulgar.
- Los créditos podrán acordarse en el Security Advisory publicado.

No se garantiza actualmente un tiempo específico de respuesta o resolución.

## Alcance

Son reportables, entre otros:

- elusión de autenticación o autorización;
- exposición de JWT, contraseñas, secretos o datos personales;
- inyección SQL o de comandos;
- acceso indebido a expedientes o calificaciones;
- alteración de auditoría o historial académico;
- dependencias vulnerables con impacto demostrable;
- configuraciones predeterminadas inseguras.

Los errores sin impacto de seguridad deben usar el canal normal de incidencias.

## Referencias

- [Reporte privado en GitHub](https://docs.github.com/en/code-security/how-tos/report-and-fix-vulnerabilities/report-privately)
- [Guía interna de hardening](security/hardening.md)
