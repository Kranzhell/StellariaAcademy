# Documentación histórica de Stellaria Academy

Este directorio conserva los documentos previos a la reorganización
documental de junio de 2026. Son **históricos**: no describen el estado
actual del proyecto y se mantienen únicamente como referencia de auditoría
y para entender la evolución del diseño.

## Estado actual

La documentación vigente (arquitectura, ADRs, referencia de API y entorno)
se regenerará durante la reconstrucción del backend, prevista desde 0.
Hasta entonces este directorio es la única pieza documental preservada y
todo su contenido se considera histórico.

## Contenido

| Archivo | Origen | Descripción |
|---|---|---|
| `api.md` | `backend/doc/api.md` | Referencia de la API anterior a la versión `/api/v1`. |
| `educore_schema_redisenado.sql` | `backend/doc/educore_schema_redisenado.sql` | Rediseño del esquema de base de datos. La fuente de verdad ejecutable es [`../../backend/migration/src/m20260531_220000_create_schema.rs`](../../backend/migration/src/m20260531_220000_create_schema.rs). |
| `educore_schema_explicacion.md` | `backend/doc/educore_schema_explicacion.md` | Explicación del rediseño del esquema. |
| `DATABASE.md` | `backend/doc/DATABASE.md` | Índice de diseño de base de datos, invariantes y política de migraciones (previo a la reconstrucción del backend). |

## Reglas de uso

- **No edite estos archivos para reflejar el estado actual.** Si un dato ha
  cambiado, corrija el documento vigente que corresponda cuando exista.
- Estos documentos pueden consultarse para entender decisiones pasadas,
  pero ninguna decisión de implementación debe basarse en ellos sin
  contrastar con el código vigente.
- Si necesita retirar definitivamente alguno, hágalo mediante un commit
  `chore:` que elimine el archivo y, si corresponde, actualice este README
  y las menciones en los demás documentos.
