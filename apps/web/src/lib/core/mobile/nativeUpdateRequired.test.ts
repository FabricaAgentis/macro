import { beforeEach, describe, expect, it } from 'vitest';
import {
  nativeUpdateRequired,
  requireNativeUpdate,
  resetNativeUpdateRequiredForTests,
} from './nativeUpdateRequired';

describe('requireNativeUpdate', () => {
  beforeEach(() => {
    resetNativeUpdateRequiredForTests();
  });

  it('keeps the first reason, so the request is shown once', () => {
    expect(nativeUpdateRequired()).toBeUndefined();

    requireNativeUpdate('Update Socius to use the local cache.');
    requireNativeUpdate('Update Socius to sync drafts.');

    expect(nativeUpdateRequired()).toBe(
      'Update Socius to use the local cache.'
    );
  });
});
