/* Anti-FOUC: resuelve el tema antes de que se pinte el primer frame.
 * Se sirve como archivo estático para cumplir `script-src 'self'` sin aflojar
 * la CSP. Debe mantenerse sincronizado con ThemeService (clave `stl-theme`). */
(function () {
  try {
    var preference = localStorage.getItem('stl-theme') || 'system';
    var systemDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
    var theme = preference === 'system' ? (systemDark ? 'dark' : 'light') : preference;
    if (theme !== 'light' && theme !== 'dark') theme = 'light';
    var root = document.documentElement;
    root.setAttribute('data-theme', theme);
    root.style.colorScheme = theme;
    document.querySelector('meta[name="theme-color"]')
      .setAttribute('content', theme === 'dark' ? '#0E1320' : '#F6F7FB');
  } catch (_) { /* sin localStorage: se conserva el tema claro */ }
})();
