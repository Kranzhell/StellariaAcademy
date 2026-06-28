# Frontend

UI de Stellaria Core.

## Estado

Pendiente de scaffolding. Aún no se generó el proyecto.

## Stack planeado

- Angular 22
- pnpm como package manager
- Componentes standalone, SCSS, routing habilitado

## Cómo generarlo

Desde la raíz del repo, con Node ≥ 20 y pnpm ≥ 9 instalados:

```bash
pnpm dlx @angular/cli@22 new frontend --package-manager=pnpm --skip-git --routing --style=scss
```

`--skip-git` se usa porque este directorio ya vive dentro de un repositorio git
en la raíz.

## Estructura esperada

Una vez generado, este directorio contendrá:

- `package.json` y `pnpm-lock.yaml`
- `angular.json`, `tsconfig.json`
- `src/` con `app/`, `main.ts`, `index.html`
- `public/` para assets estáticos
- `node_modules/`, `dist/`, `.angular/` (gitignored)

## Scripts principales (post-scaffold)

```bash
pnpm install   # instalar dependencias
pnpm start     # dev server en http://localhost:4200
pnpm build     # build de producción → dist/
```

## Integración con el backend

El backend expone la API en `http://localhost:3000` (ver
[`backend/doc/api.md`](../backend/doc/api.md)). Cómo conectar el frontend
contra esa API (proxy de Angular, CORS, o servir estáticos desde el backend)
queda por definir.
