# ADR-0001: Estructura documental y fuentes de verdad

## Status

Accepted

## Date

2026-06-28

## Context

Stellaria Academy es un monorepo con backend Rust y frontend Angular. El proyecto
necesita contexto útil tanto para desarrollo humano como para asistentes de IA,
pero una única guía acumularía información con ritmos de cambio y audiencias
distintas.

Antes de esta decisión, la documentación estaba repartida entre `README.md`,
`AGENTS.md` y archivos históricos en `backend/doc/`. Tras una reorganización
posterior, los archivos históricos viven en `docs/legacy/`. Parte de ese
contenido quedó desactualizado respecto al repositorio, como el estado del
frontend y sus pruebas. También era necesario distinguir:

- instrucciones operativas para agentes y colaboradores;
- contexto estable del producto;
- inventario verificable del código;
- diseño actual y objetivo;
- decisiones arquitectónicas;
- políticas públicas y guías internas;
- contratos y runbooks especializados.

La documentación debe escribirse mediante análisis del repositorio y entrevista
por documento. No debe convertir propuestas, comentarios históricos o
suposiciones en decisiones confirmadas.

## Decision

Se adopta una documentación distribuida por responsabilidad:

- [`AGENTS.md`](../../AGENTS.md) es el índice operativo y registra comandos,
  convenciones, quirks y reglas duraderas para humanos y agentes.
- [`CONTEXT.md`](../../CONTEXT.md) conserva propósito, alcance, estado y
  supuestos operativos estables.
- [`docs/architecture/MAP.md`](../architecture/MAP.md) inventaría la estructura
  y las responsabilidades actuales del código.
- [`docs/architecture/TECHNICAL_DESIGN.md`](../architecture/TECHNICAL_DESIGN.md)
  separa arquitectura implementada, diseño objetivo y decisiones abiertas.
- `docs/decisions/` contiene ADR numerados, con una decisión significativa por
  archivo.
- [`docs/SECURITY.md`](../SECURITY.md) contiene la política pública de reporte;
  `docs/security/` contiene arquitectura y hardening internos.
- [`backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md) es el índice
  mantenido del diseño de datos y conserva esa documentación junto al backend.
- `docs/reference/` se reserva para otros contratos técnicos mantenidos, como
  API y entorno.
- `docs/runbooks/` se reserva para procedimientos operativos, pruebas y
  despliegue.
- Los documentos raíz convencionales, como `README.md` y `CONTRIBUTING.md`,
  permanecen en la raíz cuando su descubrimiento depende de ello.

`AGENTS.md` debe enlazar las fuentes documentales vigentes y explicar su
responsabilidad. No debe duplicar su contenido extenso.

Cada documento se crea o revisa mediante este flujo:

1. inspeccionar código y documentación relacionados;
2. contrastar hallazgos con `AGENTS.md`;
3. revisar skills pertinentes sin tratarlas como fuente de verdad;
4. entrevistar antes de decidir contenido no verificable;
5. separar estado actual, objetivos, decisiones y pendientes;
6. verificar enlaces y consistencia.

Las fuentes ejecutables prevalecen:

- migraciones sobre descripciones históricas del esquema;
- código y manifiestos sobre resúmenes documentales;
- ADR aceptado sobre una propuesta anterior.

Salvo `backend/doc/DATABASE.md` (que sigue siendo el índice vigente del
esquema), los archivos previos de `backend/doc/` se migraron a `docs/legacy/`
y se consideran históricos hasta decidir si se validan, sustituyen o
retiran.

Cuando un cambio afecta una fuente vigente, su documentación se actualiza en el
mismo cambio. La deuda técnica y las propuestas materiales se registran en
Markdown bajo `docs/`; una propuesta no se presenta como aprobada. Las
decisiones aceptadas se promueven a ADR.

## Alternatives considered

### Concentrar toda la documentación en AGENTS.md

- Advantages:
  - Un único punto de lectura.
  - Descubrimiento inmediato para agentes.
- Disadvantages:
  - Mezcla operación, arquitectura, seguridad, contratos y decisiones.
  - Aumenta duplicación y riesgo de contenido obsoleto.
  - Dificulta asignar una fuente de verdad por tema.
- Reason not chosen:
  - `AGENTS.md` debe ser un índice operativo breve, no un repositorio de toda la
    documentación.

### Mantener un único documento técnico extenso

- Advantages:
  - Navegación lineal.
  - Menos archivos iniciales.
- Disadvantages:
  - Audiencias y ritmos de actualización incompatibles.
  - Las decisiones históricas quedan mezcladas con el estado actual.
  - Los cambios pequeños obligan a revisar un documento de gran alcance.
- Reason not chosen:
  - No permite separar mapa, diseño, políticas, decisiones y procedimientos.

### Conservar backend/doc como ubicación principal

- Advantages:
  - Reutiliza archivos existentes.
  - Mantiene documentación cerca del backend.
- Disadvantages:
  - Excluye la perspectiva integrada del frontend.
  - Contiene material histórico que puede contradecir el código.
  - No ofrece una estructura para ADR, seguridad o runbooks.
- Reason not chosen:
  - Stellaria se documenta como monorepo full-stack y necesita fuentes
    mantenidas a nivel raíz.

## Consequences

### Positive

- Cada tema tiene una fuente de verdad identificable.
- Humanos e IA pueden localizar contexto sin interpretar archivos históricos.
- Estado implementado y diseño objetivo permanecen separados.
- Las decisiones conservan alternativas y consecuencias.
- La actualización documental puede formar parte del mismo cambio de código.

### Negative

- Aumenta el número de archivos que deben mantenerse.
- Algunos cambios transversales requieren actualizar varias referencias.
- La calidad depende de respetar los límites y evitar duplicación.

### Risks and mitigations

- Risk: referencias rotas o documentos contradictorios.
  Mitigation: verificar enlaces y actualizar documentos afectados en el mismo
  cambio.
- Risk: tratar una propuesta como decisión vigente.
  Mitigation: etiquetar estados y usar ADR `Accepted` solo después de aprobación
  explícita.
- Risk: skills o documentos históricos introducen afirmaciones incorrectas.
  Mitigation: contrastar siempre con código, manifiestos y migraciones.
- Risk: `AGENTS.md` vuelve a crecer como documento monolítico.
  Mitigation: conservar allí solo reglas duraderas y enlaces a documentos
  especializados.

## Implementation notes

- La estructura inicial ya contiene mapa, contexto, diseño técnico, política de
  seguridad y hardening.
- Los documentos restantes se crearán individualmente, con entrevista propia.
- `DESIGN.md` está fuera de la sesión documental actual.
- `DATABASE.md` se crea después de esta etapa ADR y vive en `backend/doc/`.
- El ADR sobre versionado de API y routers Axum será una decisión separada.

## References

- [`AGENTS.md`](../../AGENTS.md)
- [`CONTEXT.md`](../../CONTEXT.md)
- [`docs/architecture/MAP.md`](../architecture/MAP.md)
- [`docs/architecture/TECHNICAL_DESIGN.md`](../architecture/TECHNICAL_DESIGN.md)
- [`docs/SECURITY.md`](../SECURITY.md)
- [`docs/security/hardening.md`](../security/hardening.md)
- [`backend/doc/DATABASE.md`](../../backend/doc/DATABASE.md)
