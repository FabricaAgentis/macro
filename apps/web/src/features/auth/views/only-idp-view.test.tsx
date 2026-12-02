import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { createSignal } from 'solid-js';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { AuthProvider } from '../context/auth-context';
import type { FakeAuthWorld } from '../tests/fake-auth-context';
import { createFakeAuth } from '../tests/fake-auth-context';
import { renderWithFakeAuth } from '../tests/render';
import { OnlyIdpView } from './only-idp-view';

const testOrigin = 'http://localhost:3000';

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  window.history.replaceState(window.history.state, '', `${testOrigin}/`);
});

const signedInWorld: Partial<FakeAuthWorld> = {
  user: {
    id: 'macro|owner@fa.test',
    email: 'owner@fa.test',
    tutorialComplete: true,
    isAgent: false,
  },
};

function setup(
  options: {
    world?: Partial<FakeAuthWorld>;
    token?: string;
    ssoError?: string;
    sessionLatencyMs?: number;
    redeem?: (token: string) => Promise<boolean>;
  } = {}
) {
  const startSso = vi.fn(async () => {});
  const fake = createFakeAuth(options.world, {
    sessionLatencyMs: options.sessionLatencyMs,
  });
  // Replaced before render: a code on the URL is redeemed as the view mounts.
  const context = options.redeem
    ? { ...fake.context, redeemSessionToken: options.redeem }
    : fake.context;
  render(() => (
    <AuthProvider value={context}>
      <OnlyIdpView
        token={options.token}
        ssoError={options.ssoError}
        startSso={startSso}
        pending={() => <p data-testid="pending">pending</p>}
        signedIn={(user) => <p data-testid="signed-in">{user().email}</p>}
      />
    </AuthProvider>
  ));
  return { fake, startSso };
}

describe('an existing session', () => {
  it('goes straight to the app without starting SSO', async () => {
    const { startSso } = setup({ world: signedInWorld });

    expect((await screen.findByTestId('signed-in')).textContent).toContain(
      'owner@fa.test'
    );
    expect(startSso).not.toHaveBeenCalled();
  });

  it('still goes to the app when a stale sso_error is on the URL', async () => {
    const { startSso } = setup({ world: signedInWorld, ssoError: 'failed' });

    expect(await screen.findByTestId('signed-in')).toBeTruthy();
    expect(startSso).not.toHaveBeenCalled();
    expect(
      screen.queryByRole('button', { name: 'Retry via Constitor' })
    ).toBeNull();
  });

  it('waits for the session to resolve before deciding to sign in', async () => {
    vi.useFakeTimers();
    const { startSso } = setup({ world: signedInWorld, sessionLatencyMs: 50 });

    expect(screen.getByTestId('pending')).toBeTruthy();
    expect(startSso).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(60);

    expect(screen.getByTestId('signed-in')).toBeTruthy();
    expect(startSso).not.toHaveBeenCalled();
  });
});

describe('a session code on the URL', () => {
  it('reads ?token= from the address bar even when the router has not passed it yet', async () => {
    window.history.replaceState(
      window.history.state,
      '',
      `${testOrigin}/app/welcome?token=from-url`
    );
    const { fake, startSso } = setup({
      world: { sessionTokens: { 'from-url': 'owner@fa.test' } },
    });

    expect((await screen.findByTestId('signed-in')).textContent).toContain(
      'owner@fa.test'
    );
    expect(fake.calls().filter((call) => call.startsWith('redeem:'))).toEqual([
      'redeem:from-url',
    ]);
    expect(startSso).not.toHaveBeenCalled();
  });

  it('is redeemed once and continues into the app, never restarting SSO', async () => {
    const { fake, startSso } = setup({
      token: 'code-1',
      world: { sessionTokens: { 'code-1': 'owner@fa.test' } },
    });

    expect((await screen.findByTestId('signed-in')).textContent).toContain(
      'owner@fa.test'
    );
    expect(fake.calls().filter((call) => call.startsWith('redeem:'))).toEqual([
      'redeem:code-1',
    ]);
    expect(startSso).not.toHaveBeenCalled();
  });

  it('shows the loader, not a new sign-in, while it is being redeemed', async () => {
    let finish: (redeemed: boolean) => void = () => {};
    const { startSso } = setup({
      token: 'slow',
      redeem: () => new Promise<boolean>((resolve) => (finish = resolve)),
    });

    expect(screen.getByTestId('pending')).toBeTruthy();
    expect(startSso).not.toHaveBeenCalled();
    finish(false);
    await screen.findByRole('button', { name: 'Retry via Constitor' });
    expect(startSso).not.toHaveBeenCalled();
  });

  it('on a rejected code shows the message and a retry button, without looping', async () => {
    const { fake, startSso } = setup({
      token: 'bad-code',
      world: { sessionTokens: {} },
    });

    expect((await screen.findByRole('alert')).textContent).toContain(
      "Sign-in was accepted, but Socius couldn't start your session."
    );
    expect(fake.notifications()).toContain('Sign-in failed. Please try again.');
    expect(startSso).not.toHaveBeenCalled();

    fireEvent.click(
      screen.getByRole('button', { name: 'Retry via Constitor' })
    );
    expect(startSso).toHaveBeenCalledTimes(1);
  });

  it('on a redeemed code that left no session stops with a retry instead of looping', async () => {
    const { startSso } = setup({
      token: 'ok-but-nothing',
      redeem: async () => true,
    });

    expect((await screen.findByRole('alert')).textContent).toContain(
      "Sign-in finished, but Socius didn't get a session."
    );
    expect(startSso).not.toHaveBeenCalled();
  });

  it('redeems a code that arrives after mount', async () => {
    const [token, setToken] = createSignal<string | undefined>(undefined);
    const startSso = vi.fn(async () => {});
    const { fake } = renderWithFakeAuth(
      () => (
        <OnlyIdpView
          token={token()}
          startSso={startSso}
          pending={() => <p data-testid="pending">pending</p>}
          signedIn={(user) => <p data-testid="signed-in">{user().email}</p>}
        />
      ),
      { sessionTokens: { late: 'owner@fa.test' } }
    );
    // Signed out with no code: SSO starts exactly once, as it must on a fresh visit.
    await waitFor(() => expect(startSso).toHaveBeenCalledTimes(1));

    setToken('late');
    expect(await screen.findByTestId('signed-in')).toBeTruthy();
    expect(fake.calls()).toContain('redeem:late');
    expect(startSso).toHaveBeenCalledTimes(1);
  });
});

describe('signed out with no code', () => {
  it('starts Constitor SSO once, by itself', async () => {
    const { startSso } = setup();

    await waitFor(() => expect(startSso).toHaveBeenCalledTimes(1));
    expect(screen.getByTestId('pending')).toBeTruthy();
    expect(
      screen.queryByRole('button', { name: /email|google|microsoft/i })
    ).toBeNull();
  });
});

describe('a refused sign-in (sso_error)', () => {
  it('shows only the message and a Retry via Constitor button', async () => {
    const { startSso } = setup({ ssoError: 'failed' });

    expect((await screen.findByRole('alert')).textContent).toContain(
      "That sign-in didn't go through."
    );
    const buttons = screen.getAllByRole('button');
    expect(buttons.map((button) => button.textContent)).toEqual([
      'Retry via Constitor',
    ]);
    // No email-code or other provider fallback.
    expect(screen.queryByPlaceholderText('you@company.com')).toBeNull();
    expect(screen.queryByText(/continue with email/i)).toBeNull();
    expect(startSso).not.toHaveBeenCalled();
  });

  it.each([
    ['admin_consent_required', 'needs an admin to approve Socius'],
    ['cancelled', 'Sign-in was cancelled.'],
  ])('explains %s', async (ssoError, text) => {
    setup({ ssoError });
    expect((await screen.findByRole('alert')).textContent).toContain(text);
  });

  it('restarts SSO only when the button is pressed', async () => {
    const { startSso } = setup({ ssoError: 'failed' });

    await screen.findByRole('alert');
    expect(startSso).not.toHaveBeenCalled();
    fireEvent.click(
      screen.getByRole('button', { name: 'Retry via Constitor' })
    );
    expect(startSso).toHaveBeenCalledTimes(1);
  });

  it('prefers a fresh session code over an old error on the URL', async () => {
    const { startSso } = setup({
      ssoError: 'failed',
      token: 'fresh',
      world: { sessionTokens: { fresh: 'owner@fa.test' } },
    });

    expect(await screen.findByTestId('signed-in')).toBeTruthy();
    expect(startSso).not.toHaveBeenCalled();
  });
});
