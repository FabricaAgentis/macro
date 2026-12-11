import { createRoot } from 'solid-js';
import { beforeEach, describe, expect, it, vi } from 'vitest';

const mocks = vi.hoisted(() => ({
  shell: undefined as 'nl' | 'en' | undefined,
  set: vi.fn(),
  analytics: vi.fn(),
}));

vi.mock('@app/lib/constitor-shell', () => ({
  get constitorLanguage() {
    return mocks.shell;
  },
}));
vi.mock('./i18n', () => ({
  browserInterfaceLanguage: undefined,
  setInterfaceLanguage: mocks.set,
}));
vi.mock('@app/lib/analytics/analytics-context', () => ({
  useAnalytics: () => ({ setInterfaceLanguage: mocks.analytics }),
}));
vi.mock('@queries/auth/user-language', () => ({
  useUserLanguageQuery: () => ({ data: { language: 'de' } }),
}));
vi.mock('@queries/team/teams', () => ({
  useCurrentTeamQuery: () => ({ data: { team: { language: 'fr' } } }),
}));
vi.mock('@queries/gate', () => ({ queryReadyGate: () => true }));

import { useInterfaceLanguageSync } from './use-interface-language-sync';

beforeEach(() => {
  mocks.shell = undefined;
  mocks.set.mockClear();
  mocks.analytics.mockClear();
});

async function run() {
  await new Promise<void>((resolve) => {
    createRoot((dispose) => {
      useInterfaceLanguageSync();
      queueMicrotask(() => {
        dispose();
        resolve();
      });
    });
  });
}

describe('the interface language follows the account, or the Constitor shell', () => {
  it('uses the account language outside the shell', async () => {
    await run();
    expect(mocks.set).toHaveBeenCalledWith('de');
  });

  it('uses the language of the shell, not the account, inside it', async () => {
    mocks.shell = 'nl';
    await run();
    expect(mocks.set).toHaveBeenCalledTimes(1);
    expect(mocks.set).toHaveBeenCalledWith('nl');
    expect(mocks.analytics).toHaveBeenCalledWith('nl');
  });

  it('shows English when the shell shows English, even for a German account', async () => {
    mocks.shell = 'en';
    await run();
    expect(mocks.set).toHaveBeenCalledWith('en');
  });
});
