import { describe, expect, it, vi } from 'vitest';

vi.mock('@app/lib/constitor-shell', () => ({
  inConstitorShell: true,
}));

import { asideCollapsedPreferenceKey } from './ViewShell';

describe('Constitor embedded view shell', () => {
  it('keeps view asides scoped but not forced closed in the shell', () => {
    expect(asideCollapsedPreferenceKey('tasks')).toBe(
      'macro:pref:view-sidebar:collapsed:constitor:tasks'
    );
    expect(asideCollapsedPreferenceKey('settings')).toBe(
      'macro:pref:view-sidebar:collapsed:constitor:settings'
    );
  });
});