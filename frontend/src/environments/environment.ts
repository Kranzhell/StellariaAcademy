export const environment = {
  production: true,
  // Ruta relativa: SPA y API comparten origen en producción. No cambiar por
  // una URL absoluta; el servidor único debe funcionar tras cualquier túnel
  // (VS Code Port Forwarding) sin recompilar ni depender de CORS.
  apiBaseUrl: '/api/v1',
};
