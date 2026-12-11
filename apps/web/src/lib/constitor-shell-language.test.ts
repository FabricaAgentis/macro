import { describe, expect, it } from 'vitest';
import { shellLanguageFrom } from './constitor-shell';

describe('the language the Constitor shell asks for', () => {
  it('takes the address first', () => {
    expect(shellLanguageFrom('?lang=nl', 'en')).toBe('nl');
    expect(shellLanguageFrom('?s0.mail.tab=sent&lang=en', null)).toBe('en');
  });

  it('falls back to the one kept for the tab when the address has none', () => {
    expect(shellLanguageFrom('', 'nl')).toBe('nl');
    expect(shellLanguageFrom('?other=1', 'en')).toBe('en');
  });

  it('knows only Dutch and English, anything else leaves the account in charge', () => {
    expect(shellLanguageFrom('?lang=de', null)).toBeUndefined();
    expect(shellLanguageFrom('?lang=', 'fr')).toBeUndefined();
    expect(shellLanguageFrom('', undefined)).toBeUndefined();
  });
});
