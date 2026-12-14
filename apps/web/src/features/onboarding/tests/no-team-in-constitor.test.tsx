import { cleanup, screen } from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { OnboardingFlowView } from '../views/onboarding-flow-view';
import { renderWithFakeOnboarding, stubOnboardingBrowser } from './render';

vi.mock('@app/lib/constitor-shell', () => ({
  inConstitorShell: true,
  constitorLanguage: 'en',
}));

const view = () => (
  <OnboardingFlowView
    next={undefined}
    checkoutReturn={undefined}
    onNavigate={vi.fn()}
    onRedirect={vi.fn()}
    onSignedOut={vi.fn()}
    renderInviteOffer={() => null}
  />
);

describe('onboarding inside Constitor without a team', () => {
  beforeEach(stubOnboardingBrowser);
  afterEach(() => {
    cleanup();
    vi.unstubAllGlobals();
  });

  it('says there is no team yet and offers no way to make one', async () => {
    renderWithFakeOnboarding(view, { teams: [], invites: [] });
    expect(await screen.findByText('No Socius team yet')).toBeTruthy();
    expect(screen.queryByRole('button', { name: /create/i })).toBeNull();
    expect(screen.queryByRole('button', { name: /skip|continue|bypass/i })).toBeNull();
  });

  it('leaves onboarding as it was for someone who is on a team', async () => {
    renderWithFakeOnboarding(view, {
      teams: [{ id: 't1', name: 'Example', ownerId: 'someone' }] as never,
      invites: [],
    });
    await Promise.resolve();
    expect(screen.queryByText('No Socius team yet')).toBeNull();
  });
});
