import { afterEach, describe, expect, it, vi } from 'vitest';

import { copyToClipboard } from './clipboard.util';

describe('copyToClipboard', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('usa navigator.clipboard cuando hay contexto seguro', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    vi.stubGlobal('navigator', { clipboard: { writeText } });

    expect(await copyToClipboard('Stellaria4829')).toBe(true);
    expect(writeText).toHaveBeenCalledWith('Stellaria4829');
  });

  it('cae a execCommand en HTTP LAN sin navigator.clipboard', async () => {
    vi.stubGlobal('navigator', {});
    const execCommand = vi.fn().mockReturnValue(true);
    Object.defineProperty(document, 'execCommand', {
      configurable: true,
      value: execCommand,
    });

    expect(await copyToClipboard('Stellaria4829')).toBe(true);
    expect(execCommand).toHaveBeenCalledWith('copy');
    expect(document.querySelector('textarea')).toBeNull();
  });
});
