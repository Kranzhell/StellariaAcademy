import { environment } from '@env/environment';

export function resolvePublicAssetUrl(url: string): string {
  if (/^https?:[/][/]/i.test(url)) {
    return url;
  }
  const origin = /^(https?:\/\/[^/]+)/i.exec(environment.apiBaseUrl)?.[1];
  return origin && url.startsWith('/') ? `${origin}${url}` : url;
}
