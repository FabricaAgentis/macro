import { describe, expect, it } from 'vitest';
import { isConstitorShellQuery } from './constitor-shell';

describe('constitor_shell embed flag', () => {
  it('is on only with constitor_shell=1', () => {
    expect(isConstitorShellQuery('')).toBe(false);
    expect(isConstitorShellQuery('constitor_shell=0')).toBe(false);
    expect(isConstitorShellQuery('constitor_shell=1&lang=nl')).toBe(true);
  });
});