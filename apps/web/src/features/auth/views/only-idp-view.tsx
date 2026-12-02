import { fireAndForget } from '@core/util/fireAndForget';
import {
  type Accessor,
  createEffect,
  createSignal,
  type JSX,
  Match,
  on,
  Show,
  Switch,
} from 'solid-js';
import { AuthButton } from '../components/form-fields';
import { LoginCard } from '../components/login-card';
import { type AuthUser, useAuthContext } from '../context/auth-context';
import { sessionTokenFromLocation, sessionTokenParam } from '../core/email-code';
import { createSessionIdentity } from '../primitives/session';

/**
 * Constitor patch P-2: what the person is told after a refused or failed
 * sign-in through the one configured identity provider. There is no
 * email-code fallback in this build, so the only way on is a retry.
 */
export function onlyIdpErrorMessage(
  reason: 'redeem-failed' | 'not-signed-in' | string
): string {
  switch (reason) {
    case 'admin_consent_required':
      return 'Your organisation needs an admin to approve Socius before you can sign in.';
    case 'cancelled':
      return 'Sign-in was cancelled.';
    case 'redeem-failed':
      return "Sign-in was accepted, but Socius couldn't start your session.";
    case 'not-signed-in':
      return "Sign-in finished, but Socius didn't get a session. Please try again.";
    default:
      return "That sign-in didn't go through.";
  }
}

/** Where a session code redemption stands. */
type Redemption = 'idle' | 'redeeming' | 'redeemed' | 'failed';

/**
 * /login and /welcome in a build with a single identity provider.
 *
 * - A session that already exists continues straight into the app.
 * - A session code on the URL (`?token=`, as the auth service appends after an
 *   SSO return) is redeemed once, as the stock sign-in does.
 * - SSO starts by itself only when signed out, with no code on the URL and no
 *   earlier failure. Every return that fails shows a message and a button
 *   instead, so a refused person never loops between Macro and the provider.
 */
export function OnlyIdpView(props: {
  /** Leaves for the one identity provider; on web the page navigates away. */
  startSso: () => Promise<void>;
  /** The session code an SSO return put on the URL. */
  token?: string;
  /** Why the provider sign-in came back without completing (`?sso_error=`). */
  ssoError?: string;
  /** Shown while the session or a redemption is still resolving. */
  pending: () => JSX.Element;
  /** What a signed-in visitor sees instead. */
  signedIn: (user: Accessor<AuthUser>) => JSX.Element;
}) {
  const context = useAuthContext();
  createSessionIdentity(context);

  // Read `?token=` from the address bar on the first render, before effects
  // run. `useSearchParams` can still be empty then; auto-starting SSO would
  // strip the code and loop. The router value wins if it arrives later.
  const tokenAtMount = sessionTokenFromLocation();
  const code = () => sessionTokenParam(props.token) ?? tokenAtMount;

  const dropTokenFromUrl = () => {
    if (typeof window === 'undefined') return;
    const url = new URL(window.location.href);
    if (!url.searchParams.has('token')) return;
    url.searchParams.delete('token');
    window.history.replaceState(window.history.state, '', url);
  };

  const [redemption, setRedemption] = createSignal<Redemption>('idle');
  const attempted = new Set<string>();
  createEffect(
    on(
      () => code(),
      async (sessionCode) => {
        if (!sessionCode || attempted.has(sessionCode)) return;
        attempted.add(sessionCode);
        setRedemption('redeeming');
        let redeemed = false;
        try {
          redeemed = await context.redeemSessionToken(sessionCode);
        } catch (error) {
          console.error('Failed to redeem session code', error);
        }
        setRedemption(redeemed ? 'redeemed' : 'failed');
        // Safe to drop now: redemption has finished (success or failure).
        dropTokenFromUrl();
        if (!redeemed)
          context.notifyFailure('Sign-in failed. Please try again.');
      }
    )
  );

  const user = () => {
    const session = context.session();
    return session.t === 'signed-in' ? session.user : undefined;
  };
  const resolving = () => context.session().t === 'loading';
  const redeeming = () =>
    redemption() === 'redeeming' || (!!code() && redemption() === 'idle');

  // A failed redemption, or a redeemed code that left no session, is a reason
  // to stop; a refused sign-in (`sso_error`) only counts when no new code came.
  const failure = (): string | undefined => {
    if (redemption() === 'failed') return 'redeem-failed';
    if (redemption() === 'redeemed' && !user()) return 'not-signed-in';
    if (!code() && props.ssoError) return props.ssoError;
    return undefined;
  };

  const [started, setStarted] = createSignal(false);
  const start = () => fireAndForget(props.startSso(), 'auth');
  createEffect(() => {
    if (started()) return;
    if (resolving() || user()) return;
    // A code on the URL must be redeemed first; never auto-start or strip it.
    if (code() || redeeming()) return;
    // A refused return stays on the retry button until the person asks.
    if (props.ssoError || failure() !== undefined) return;
    setStarted(true);
    start();
  });

  return (
    <Show when={!resolving()} fallback={props.pending()}>
      <Show
        when={user()}
        fallback={
          <Switch fallback={props.pending()}>
            <Match when={redeeming()}>{props.pending()}</Match>
            <Match when={failure()}>
              {(reason) => (
                <LoginCard compact={false}>
                  <p
                    role="alert"
                    class="mb-6 text-center text-sm leading-6 text-ink-muted"
                  >
                    {onlyIdpErrorMessage(reason())}
                  </p>
                  <AuthButton autofocus onClick={start}>
                    Retry via Constitor
                  </AuthButton>
                </LoginCard>
              )}
            </Match>
          </Switch>
        }
      >
        {(signedIn) => (
          // Refreshes update the existing workspace; only changing accounts
          // should remount it.
          <Show when={signedIn().id} keyed>
            {(_id) => props.signedIn(signedIn)}
          </Show>
        )}
      </Show>
    </Show>
  );
}
