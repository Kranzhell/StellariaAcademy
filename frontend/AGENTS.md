# Frontend — Angular 22.2 / Vitest 4

App Angular standalone (`stellaria-web`). Lee primero el `AGENTS.md` de la
raíz; el detalle operativo vive en las skills canónicas de `.opencode/skills/`.

- Componentes, señales, formularios reactivos, guards y specs: skill
  **`angular-vitest`**.
- Tokens `--stl-*`, badges EBRA, Tailwind v4, a11y y Penpot: skill
  **`stl-design`**.
- Dominio escolar y permisos: skill **`stellaria-domain`**.
- Búsqueda de código: skill **`code-search`** (MCP `greplm`).

Versiones: Angular 22.2.7, TypeScript 6.0.3, Vitest 4.1.9 (`ng test`),
Tailwind 4.3.3, Node 26 LTS y pnpm 12.18.0. Sin Angular Material.

```sh
pnpm start
pnpm build   # producción, sin source maps
pnpm test    # Vitest + jsdom
```

No hay skills locales en `frontend/`. El bundle se sirve desde el mismo
binario Loco en producción (CORS desactivado, 100 % offline en LAN).
