import { describe, expect, it, vi } from 'vitest';

vi.mock('@app/lib/constitor-shell', () => ({
  inConstitorShell: true,
}));

import { createRoot } from 'solid-js';
import { asideCollapsedPreferenceKey, asideCollapsedSignal } from './ViewShell';

describe('Constitor embedded view shell', () => {
  it('keeps view asides scoped but not forced closed in the shell', () => {
    expect(asideCollapsedPreferenceKey('tasks')).toBe(
      'macro:pref:view-sidebar:collapsed:constitor:tasks'
    );
    expect(asideCollapsedPreferenceKey('settings')).toBe(
      'macro:pref:view-sidebar:collapsed:constitor:settings'
    );
  });

  it('P-18: a side column starts open in the shell and the choice is not kept', () => {
    const key = asideCollapsedPreferenceKey('crm');
    localStorage.setItem(key, 'true');
    createRoot((dispose) => {
      const [collapsed, setCollapsed] = asideCollapsedSignal('crm');
      expect(collapsed()).toBe(false);
      setCollapsed(true);
      expect(collapsed()).toBe(true);
      dispose();
    });
    expect(localStorage.getItem(key)).toBe('true');
    createRoot((dispose) => {
      expect(asideCollapsedSignal('crm')[0]()).toBe(false);
      dispose();
    });
  });
});