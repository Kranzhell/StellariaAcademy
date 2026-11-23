// =============================================================================
// Copia al portapapeles en LAN sin HTTPS
// =============================================================================
// El servidor del colegio se sirve por HTTP dentro de la red local, donde
// `navigator.clipboard` no está disponible (requiere contexto seguro). Se
// mantiene el fallback con un textarea oculto y `execCommand('copy')` para que
// el botón «Copiar» funcione también en ese escenario.
// =============================================================================

/** Copia el texto y devuelve si el navegador lo aceptó. */
export async function copyToClipboard(text: string): Promise<boolean> {
  if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // Permiso denegado o contexto inseguro: se intenta el fallback.
    }
  }
  if (typeof document === 'undefined') return false;

  const textarea = document.createElement('textarea');
  textarea.value = text;
  textarea.setAttribute('readonly', '');
  textarea.style.position = 'fixed';
  textarea.style.opacity = '0';
  textarea.style.pointerEvents = 'none';
  document.body.appendChild(textarea);
  textarea.select();
  let copied = false;
  try {
    copied = document.execCommand('copy');
  } catch {
    copied = false;
  }
  textarea.remove();
  return copied;
}
