import { describe, expect, it, vi } from 'vitest';

vi.mock('@app/lib/constitor-shell', () => ({
  inConstitorShell: true,
}));

import { CONSTITOR_SHELL_NO_ASIDE } from './ViewShell';

describe('Constitor embedded view shell', () => {
  it('hides the view aside for Socius primary routes', () => {
    expect(CONSTITOR_SHELL_NO_ASIDE).toEqual([
      'home',
      'tasks',
      'email',
      'crm',
      'documents',
      'calendar',
      'channels',
    ]);
  });
});